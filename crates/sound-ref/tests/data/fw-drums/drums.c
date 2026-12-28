/* SPDX-License-Identifier: GPL-3.0-or-later
 * Drum machine (0 in -> 2 out, part 2): eight synthesised voices and a step sequencer clocked
 * sample-accurately by the engine transport (include/block.h, g_tp.trig_*).
 *
 * Voices (classic subtractive/analog drum synthesis, as described in public tutorials such as
 * G. Reid, "Synth Secrets", Sound On Sound 2001-2002, parts on kick, snare, hi-hat, claps and
 * cowbells):
 *   0 kick     sine with an exponential pitch sweep, plus a short noise click
 *   1 snare    two tuned sine modes plus high-passed noise
 *   2 closed   six square oscillators at inharmonic ratios, high-passed, short decay
 *   3 open     the same metal source, long decay; choked by the closed hat
 *   4 tom lo   sine with a small pitch sweep
 *   5 tom hi   (also plays the mid toms, 4 semitones lower)
 *   6 clap     band-passed noise in three quick bursts and a tail
 *   7 perc     rim (sine click + noise) or cowbell (two squares, band-passed)
 * Oscillators are a sine-like cubic of a triangle phase (a few % harmonics, which drums hide);
 * the per-sample loops are the assembly kernels of lib/drm_kern.h.
 *
 * Sequencer: 16 patterns of up to 32 steps x 8 lanes, velocities 0..127 (EV_PATTERN, packed
 * four per word, byte 0 first, step-major). EV_CHAIN plays patterns in order and loops. A
 * pattern change by parameter takes effect at the next pattern boundary while playing. Each
 * step is reported to the host: MSG_STEP {step in pattern, pattern id, absolute step}.
 */
#include "block.h"
#include "blocks.h"
#include "proto.h"
#include "dmath.h"
#include "filt.h"
#include "drm_kern.h"

#define DR_VOICES     8
#define DR_PATTERNS   16
#define DR_STEPS      32
#define DR_PWORDS     (DR_STEPS * DR_VOICES / 4)
#define DR_MAXEV      8

#define V_KICK  0
#define V_SNARE 1
#define V_CHH   2
#define V_OHH   3
#define V_TOML  4
#define V_TOMH  5
#define V_CLAP  6
#define V_PERC  7

#define P_MASTER  32
#define P_PATTERN 33
#define P_SEQ     34
#define N_PARAMS  35

typedef struct dvoice {
    uint32_t active;
    float amp, adec;         /* main envelope and its per-sample factor */
    float nenv, ndec;        /* noise / click envelope */
    float penv, pdec;        /* pitch envelope */
    float ph[6], inc[6];     /* oscillator phases in cycles, increments per sample */
    float bend;              /* pitch sweep depth (x f0) */
    float gain;              /* velocity (x level) */
    float lp, hp_state;      /* one-pole states */
    biquad bq;
    uint32_t t;              /* samples since trigger */
    uint32_t mode;           /* perc: 0 rim, 1 cowbell */
} dvoice;

typedef struct dev { uint32_t off, voice, mode; float vel, tune; } dev;

typedef struct drums_st {
    dvoice v[DR_VOICES];
    float level[DR_VOICES], tune[DR_VOICES], decay[DR_VOICES], pan[DR_VOICES];
    float gl[DR_VOICES], gr[DR_VOICES];
    float master;
    uint32_t seq_on, pattern_param;
    /* sequencer */
    uint32_t pat[DR_PATTERNS][DR_PWORDS];
    uint32_t pat_steps[DR_PATTERNS], pat_voices[DR_PATTERNS];
    uint32_t chain[DR_PATTERNS], chain_n, chain_pos;
    uint32_t cur, origin, last_step, have_last;
    /* MIDI triggers waiting for the next block */
    dev pend[DR_MAXEV];
    uint32_t n_pend;
    uint32_t rng;
} drums_st;

static const blk_param drums_p[N_PARAMS] = {
    /* per voice: level dB, tune semitones, decay (x), pan */
    {-60.0f, 6.0f, 0.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, 0.0f, PF_SMOOTH},
    {-60.0f, 6.0f, 0.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, 0.0f, PF_SMOOTH},
    {-60.0f, 6.0f, -4.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, 0.2f, PF_SMOOTH},
    {-60.0f, 6.0f, -6.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, 0.2f, PF_SMOOTH},
    {-60.0f, 6.0f, -2.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, -0.3f, PF_SMOOTH},
    {-60.0f, 6.0f, -2.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, 0.3f, PF_SMOOTH},
    {-60.0f, 6.0f, -3.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, -0.1f, PF_SMOOTH},
    {-60.0f, 6.0f, -6.0f, PF_SMOOTH}, {-12.0f, 12.0f, 0.0f, 0}, {0.25f, 4.0f, 1.0f, 0}, {-1.0f, 1.0f, 0.1f, PF_SMOOTH},
    {-60.0f, 12.0f, 0.0f, PF_SMOOTH},   /* 32 master level dB */
    {0.0f, 15.0f, 0.0f, PF_INT},        /* 33 pattern */
    {0.0f, 1.0f, 1.0f, PF_INT},         /* 34 sequencer on */
};

static float fac(float tau_s)
{
    /* per-sample factor of an exponential decay with time constant tau */
    return dm_exp(-1.0f / (tau_s * DSP_FS_F));
}

/* Base pitch (Hz) and decay time constant (s) per voice. */
static const float base_hz[DR_VOICES] = {52.0f, 185.0f, 1.0f, 1.0f, 98.0f, 165.0f, 1100.0f, 1700.0f};
static const float base_tau[DR_VOICES] = {0.32f, 0.07f, 0.035f, 0.30f, 0.30f, 0.26f, 0.12f, 0.018f};
/* Inharmonic ratios of the metal source, scaled to a 400 Hz base. */
static const float metal[6] = {1.0f, 1.4827f, 1.8003f, 2.5463f, 2.6304f, 3.8971f};

static void trigger(drums_st *d, uint32_t v, float vel, float tune_off, uint32_t mode)
{
    dvoice *x = &d->v[v];
    float tune = dm_exp2((d->tune[v] + tune_off) * 0.0833333333f);
    float dec = d->decay[v];
    float f = base_hz[v] * tune / DSP_FS_F;
    uint32_t k;
    x->active = 1;
    x->t = 0;
    x->gain = vel;
    x->amp = 1.0f;
    x->adec = fac(base_tau[v] * dec);
    x->mode = mode;
    x->lp = 0.0f;
    x->hp_state = 0.0f;
    switch (v) {
    case V_KICK:
        x->ph[0] = 0.25f;
        x->inc[0] = f;
        x->penv = 1.0f;
        x->pdec = fac(0.028f);
        x->bend = 3.2f;
        x->nenv = 1.0f;
        x->ndec = fac(0.0015f);
        break;
    case V_SNARE:
        x->ph[0] = x->ph[1] = 0.25f;
        x->inc[0] = f;
        x->inc[1] = f * 1.78f;
        x->nenv = 1.0f;
        x->ndec = fac(0.16f * dec);
        bq_design(&x->bq, BQ_HP, 1400.0f, 0.7f, 0.0f, DSP_FS_F);
        bq_reset(&x->bq);
        break;
    case V_CHH:
    case V_OHH:
        for (k = 0; k < 6; k++) {
            x->ph[k] = 0.0f;
            x->inc[k] = 400.0f * metal[k] * tune / DSP_FS_F;
        }
        bq_design(&x->bq, BQ_HP, 7000.0f, 0.9f, 0.0f, DSP_FS_F);
        bq_reset(&x->bq);
        break;
    case V_TOML:
    case V_TOMH:
        x->ph[0] = 0.25f;
        x->inc[0] = f;
        x->penv = 1.0f;
        x->pdec = fac(0.09f);
        x->bend = 0.6f;
        x->nenv = 1.0f;
        x->ndec = fac(0.004f);
        break;
    case V_CLAP:
        x->nenv = 1.0f;
        x->ndec = fac(0.004f);
        bq_design(&x->bq, BQ_BP, 1100.0f * tune, 1.4f, 0.0f, DSP_FS_F);
        bq_reset(&x->bq);
        break;
    default: /* V_PERC */
        if (mode) {
            x->inc[0] = 540.0f * tune / DSP_FS_F;
            x->inc[1] = 800.0f * tune / DSP_FS_F;
            x->ph[0] = x->ph[1] = 0.0f;
            x->adec = fac(0.14f * dec);
            x->nenv = 1.0f;          /* fast initial part of the two-stage decay */
            x->ndec = fac(0.012f);
            bq_design(&x->bq, BQ_BP, 800.0f * tune, 2.5f, 0.0f, DSP_FS_F);
        } else {
            x->ph[0] = 0.25f;
            x->inc[0] = f;
            x->nenv = 1.0f;
            x->ndec = fac(0.004f);
            bq_design(&x->bq, BQ_BP, 2500.0f * tune, 1.0f, 0.0f, DSP_FS_F);
        }
        bq_reset(&x->bq);
        break;
    }
}

static float tA[DSP_BLOCK], tB[DSP_BLOCK];

static void k_osc(dvoice *x, uint32_t o, float *out, uint32_t n, float gain)
{
    dk_osc_a a;
    a.out = out;
    a.n = n;
    a.ph = x->ph[o];
    a.inc = x->inc[o];
    a.ib = o == 0 ? x->inc[0] * x->bend : 0.0f;
    a.penv = o == 0 ? x->penv : 0.0f;
    a.pdec = x->pdec;
    a.amp = x->amp;
    a.adec = x->adec;
    a.gain = gain;
    dk_osc(&a);
    x->ph[o] = a.ph;
    if (o == 0)
        x->penv = a.penv;
    x->amp = a.amp;
}

static void k_noise(drums_st *d, float *out, uint32_t n, float *env, float dec, float gain)
{
    dk_noise_a a;
    a.out = out;
    a.n = n;
    a.rng = &d->rng;
    a.env = *env;
    a.dec = dec;
    a.gain = gain;
    dk_noise(&a);
    *env = a.env;
}

static void k_env(const float *src, float *out, uint32_t n, float *env, float dec, float gain)
{
    dk_env_a a;
    a.src = src;
    a.out = out;
    a.n = n;
    a.env = *env;
    a.dec = dec;
    a.gain = gain;
    dk_envmix(&a);
    *env = a.env;
}

static void k_bq(biquad *f, float *x, uint32_t n)
{
    dk_bq_a a;
    a.f = f;
    a.x = x;
    a.y = x;
    a.n = n;
    dk_bq(&a);
}

static void k_sq(dvoice *x, float *out, uint32_t n, uint32_t k, float scale)
{
    dk_sq_a a;
    a.out = out;
    a.n = n;
    a.ph = x->ph;
    a.inc = x->inc;
    a.k = k;
    a.scale = scale;
    dk_squares(&a);
}

/* Filtered noise into tB (gain 1, no envelope). */
static void noise_bq(drums_st *d, dvoice *x, uint32_t n)
{
    float one = 1.0f;
    dk_zero(tB, n);
    k_noise(d, tB, n, &one, 1.0f, 1.0f);
    k_bq(&x->bq, tB, n);
}

/* Renders samples [i0, i1) of voice v, adding into L/R. */
static void render(drums_st *d, uint32_t v, float *L, float *R, uint32_t i0, uint32_t i1)
{
    dvoice *x = &d->v[v];
    uint32_t n = i1 - i0;
    dk_pan_a pa;
    if (!x->active || i1 <= i0)
        return;
    dk_zero(tA, n);
    switch (v) {
    case V_KICK:
        k_osc(x, 0, tA, n, 1.0f);
        k_noise(d, tA, n, &x->nenv, x->ndec, 0.35f);
        break;
    case V_SNARE: {
        float a0 = x->amp;
        k_osc(x, 0, tA, n, 0.6f);
        x->amp = a0;
        k_osc(x, 1, tA, n, 0.35f);
        noise_bq(d, x, n);
        k_env(tB, tA, n, &x->nenv, x->ndec, 0.9f);
        break;
    }
    case V_CHH:
    case V_OHH:
        dk_zero(tB, n);
        k_sq(x, tB, n, 6, 0.25f);
        k_bq(&x->bq, tB, n);
        k_env(tB, tA, n, &x->amp, x->adec, 1.0f);
        break;
    case V_TOML:
    case V_TOMH:
        k_osc(x, 0, tA, n, 1.0f);
        k_noise(d, tA, n, &x->nenv, x->ndec, 0.15f);
        break;
    case V_CLAP: {
        /* three bursts 9 ms (432 samples) apart, then the tail on the main envelope */
        uint32_t i = 0;
        noise_bq(d, x, n);
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
#pragma loop_count(4) /* WCET: at most three burst boundaries inside one segment */
#endif
        while (i < n) {
            uint32_t t = x->t + i, m = n - i;
            if (t == 432u || t == 864u)
                x->nenv = 1.0f;
            if (t < 1296u) {
                uint32_t next = t < 432u ? 432u : (t < 864u ? 864u : 1296u);
                if (m > next - t)
                    m = next - t;
                k_env(tB + i, tA + i, m, &x->nenv, x->ndec, 1.6f);
                if (t + m == 1296u)
                    x->amp = 1.0f;
            } else {
                k_env(tB + i, tA + i, m, &x->amp, x->adec, 1.6f);
            }
            i += m;
        }
        break;
    }
    default: /* V_PERC */
        if (x->mode) {
            float a0 = x->amp;
            dk_zero(tB, n);
            k_sq(x, tB, n, 2, 0.5f);
            k_bq(&x->bq, tB, n);
            k_env(tB, tA, n, &a0, x->adec, 0.6f);
            k_env(tB, tA, n, &x->nenv, x->ndec, 0.4f);
            x->amp = a0;
        } else {
            k_osc(x, 0, tA, n, 0.7f);
            noise_bq(d, x, n);
            k_env(tB, tA, n, &x->nenv, x->ndec, 0.8f);
        }
        break;
    }
    x->t += n;
    pa.src = tA;
    pa.L = L + i0;
    pa.R = R + i0;
    pa.n = n;
    pa.gl = d->gl[v] * x->gain * d->master;
    pa.gr = d->gr[v] * x->gain * d->master;
    dk_pan(&pa);
    if (x->amp < 3e-5f && (v != V_CLAP || x->t >= 1296u))
        x->active = 0;
}

static uint32_t vel_at(const drums_st *d, uint32_t p, uint32_t step, uint32_t lane)
{
    uint32_t b;
    if (lane >= d->pat_voices[p])
        return 0;
    b = step * d->pat_voices[p] + lane;
    if (b >= DR_PWORDS * 4u)
        return 0;
    return (d->pat[p][b >> 2] >> (8u * (b & 3u))) & 0x7Fu;
}

static uint32_t first_pattern(const drums_st *d)
{
    return d->chain_n ? d->chain[0] : d->pattern_param;
}

/* The pattern step for absolute transport step s; advances the chain at pattern ends. */
static uint32_t seq_position(drums_st *d, uint32_t s)
{
    uint32_t steps, pos;
    if (!d->have_last || s != d->last_step + 1u) {
        /* start or jump: patterns are laid out from step 0 of the song */
        d->chain_pos = 0;
        d->cur = first_pattern(d);
        steps = d->pat_steps[d->cur] ? d->pat_steps[d->cur] : 16u;
        d->origin = s - (s % steps);
    }
    d->have_last = 1;
    d->last_step = s;
    steps = d->pat_steps[d->cur] ? d->pat_steps[d->cur] : 16u;
    pos = s - d->origin;
    if (pos >= steps) {
        d->origin += steps;
        if (d->chain_n) {
            d->chain_pos = (d->chain_pos + 1u) % d->chain_n;
            d->cur = d->chain[d->chain_pos];
        } else {
            d->cur = d->pattern_param;
        }
        pos = s - d->origin;
        steps = d->pat_steps[d->cur] ? d->pat_steps[d->cur] : 16u;
        if (pos >= steps)
            pos = 0;
    }
    return pos;
}

static void add_ev(dev *evs, uint32_t *n, uint32_t off, uint32_t voice, float vel, float tune,
                   uint32_t mode)
{
    uint32_t i, j;
    if (*n >= DR_MAXEV * 2u)
        return;
    /* keep sorted by offset (insertion) */
    i = *n;
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
#pragma loop_count(16) /* WCET: *n < DR_MAXEV * 2 */
#endif
    while (i > 0 && evs[i - 1].off > off)
        i--;
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
#pragma loop_count(16) /* WCET: *n < DR_MAXEV * 2 */
#endif
    for (j = *n; j > i; j--)
        evs[j] = evs[j - 1];
    evs[i].off = off;
    evs[i].voice = voice;
    evs[i].vel = vel;
    evs[i].tune = tune;
    evs[i].mode = mode;
    (*n)++;
}

static void drums_proc(void *st, float *const *in, float *const *out, uint32_t n)
{
    drums_st *d = (drums_st *)st;
    dev evs[DR_MAXEV * 2];
    uint32_t nev = 0, i, k, v;
    float *L = out[0], *R = out[1];
    (void)in;
    dk_zero(L, n);
    dk_zero(R, n);
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
    #pragma loop_count(8) /* WCET: n_pend <= DR_MAXEV */
#endif
    for (i = 0; i < d->n_pend; i++)
        add_ev(evs, &nev, 0, d->pend[i].voice, d->pend[i].vel, d->pend[i].tune, d->pend[i].mode);
    d->n_pend = 0;
    if (!g_tp.playing)
        d->have_last = 0;
    if (d->seq_on) {
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
        #pragma loop_count(4) /* WCET: trig_n <= TP_MAX_TRIG */
#endif
        for (k = 0; k < g_tp.trig_n; k++) {
            uint32_t s = g_tp.trig_step[k], pos = seq_position(d, s), rep[3];
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
            #pragma loop_count(8) /* WCET: DR_VOICES */
#endif
            for (v = 0; v < DR_VOICES; v++) {
                uint32_t vel = vel_at(d, d->cur, pos, v);
                if (vel)
                    /* sequenced hits play at the voice's own tune (no per-hit offset) */
                    add_ev(evs, &nev, g_tp.trig_off[k], v, (float)vel * (1.0f / 127.0f), 0.0f,
                           0);
            }
            rep[0] = pos;
            rep[1] = d->cur;
            rep[2] = s;
            engine_report(MSG_STEP, rep, 3);
        }
    }
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
    #pragma loop_count(8) /* WCET: DR_VOICES */
#endif
    for (v = 0; v < DR_VOICES; v++) {
        uint32_t at = 0;
#ifdef __SHARC__ /* timing-analysis loop bound (sharc-cc .wcet.loops); host compilers do not know it */
        #pragma loop_count(16) /* WCET: nev <= DR_MAXEV * 2 */
#endif
        for (k = 0; k < nev; k++) {
            uint32_t ev_v = evs[k].voice;
            int choke = (v == V_OHH && ev_v == V_CHH);
            if (ev_v != v && !choke)
                continue;
            render(d, v, L, R, at, evs[k].off);
            at = evs[k].off;
            if (choke)
                d->v[V_OHH].active = 0;
            else
                trigger(d, v, evs[k].vel, evs[k].tune, evs[k].mode);
        }
        render(d, v, L, R, at, n);
    }
}

static void pan_gains(drums_st *d, uint32_t v)
{
    float a = (d->pan[v] + 1.0f) * 0.25f * DM_PI, g = dm_db2lin(d->level[v]);
    d->gl[v] = g * dm_cos(a);
    d->gr[v] = g * dm_sin(a);
}

static void drums_param(void *st, uint32_t idx, float val)
{
    drums_st *d = (drums_st *)st;
    if (idx < 32u) {
        uint32_t v = idx >> 2;
        switch (idx & 3u) {
        case 0: d->level[v] = val; pan_gains(d, v); break;
        case 1: d->tune[v] = val; break;
        case 2: d->decay[v] = val; break;
        default: d->pan[v] = val; pan_gains(d, v); break;
        }
    } else if (idx == P_MASTER) {
        d->master = dm_db2lin(val);
    } else if (idx == P_PATTERN) {
        d->pattern_param = (uint32_t)val < DR_PATTERNS ? (uint32_t)val : 0u;
        if (!g_tp.playing || !d->have_last)
            d->cur = d->pattern_param;
    } else if (idx == P_SEQ) {
        d->seq_on = val > 0.5f;
    }
}

static int drums_init(void *st)
{
    drums_st *d = (drums_st *)st;
    uint32_t p;
    d->rng = 0x2545F491u;
    for (p = 0; p < DR_PATTERNS; p++) {
        d->pat_steps[p] = 16;
        d->pat_voices[p] = DR_VOICES;
    }
    return 1;
}

static void drums_reset(void *st)
{
    drums_st *d = (drums_st *)st;
    uint32_t v;
    for (v = 0; v < DR_VOICES; v++)
        d->v[v].active = 0;
}

static void queue(drums_st *d, uint32_t v, float vel, float tune, uint32_t mode)
{
    if (d->n_pend >= DR_MAXEV)
        return;
    d->pend[d->n_pend].voice = v;
    d->pend[d->n_pend].vel = vel;
    d->pend[d->n_pend].tune = tune;
    d->pend[d->n_pend].mode = mode;
    d->n_pend++;
}

static void drums_event(void *st, uint32_t kind, const uint32_t *a, uint32_t n)
{
    drums_st *d = (drums_st *)st;
    uint32_t i;
    switch (kind) {
    case EV_NOTE_ON: {
        float vel;
        if (n < 2)
            return;
        vel = dm_clamp(hf(a[1]), 0.0f, 1.0f);
        switch (a[0]) {
        case 35: case 36: queue(d, V_KICK, vel, 0.0f, 0); break;
        case 38: case 40: queue(d, V_SNARE, vel, 0.0f, 0); break;
        case 42: case 44: queue(d, V_CHH, vel, 0.0f, 0); break;
        case 46: queue(d, V_OHH, vel, 0.0f, 0); break;
        case 41: case 43: queue(d, V_TOML, vel, 0.0f, 0); break;
        case 45: case 47: queue(d, V_TOMH, vel, -4.0f, 0); break;
        case 48: case 50: queue(d, V_TOMH, vel, 0.0f, 0); break;
        case 39: queue(d, V_CLAP, vel, 0.0f, 0); break;
        case 37: queue(d, V_PERC, vel, 0.0f, 0); break;
        case 56: queue(d, V_PERC, vel, 0.0f, 1); break;
        default: break;
        }
        break;
    }
    case EV_PATTERN: {
        uint32_t p, words;
        if (n < 3 || a[0] >= DR_PATTERNS)
            return;
        p = a[0];
        d->pat_steps[p] = a[1] < 1u ? 1u : (a[1] > DR_STEPS ? DR_STEPS : a[1]);
        d->pat_voices[p] = a[2] > DR_VOICES ? DR_VOICES : a[2];
        /* lanes beyond DR_VOICES are not kept: repack when the host sends more */
        words = n - 3u;
        if (a[2] > DR_VOICES) {
            uint32_t s, l;
            for (i = 0; i < DR_PWORDS; i++)
                d->pat[p][i] = 0;
            for (s = 0; s < d->pat_steps[p]; s++)
                for (l = 0; l < DR_VOICES; l++) {
                    uint32_t b = s * a[2] + l, ob = s * DR_VOICES + l, vv;
                    if ((b >> 2) >= words)
                        continue;
                    vv = (a[3 + (b >> 2)] >> (8u * (b & 3u))) & 0xFFu;
                    d->pat[p][ob >> 2] |= vv << (8u * (ob & 3u));
                }
        } else {
            for (i = 0; i < DR_PWORDS; i++)
                d->pat[p][i] = i < words ? a[3 + i] : 0u;
        }
        break;
    }
    case EV_CHAIN:
        if (n < 1)
            return;
        d->chain_n = a[0] > DR_PATTERNS ? DR_PATTERNS : a[0];
        if (d->chain_n > n - 1u)
            d->chain_n = n - 1u;
        for (i = 0; i < d->chain_n; i++)
            d->chain[i] = a[1 + i] < DR_PATTERNS ? a[1 + i] : 0u;
        d->have_last = 0;   /* restart the chain at the next step */
        break;
    case EV_ALL_OFF:
        drums_reset(st);
        d->n_pend = 0;
        break;
    case EV_TRANSPORT:
        if (g_tp.started)
            d->have_last = 0;
        break;
    default:
        break;
    }
}

const blk_class blk_drums = {T_DRUMS, 0, 2, N_PARAMS, drums_p, sizeof(drums_st), drums_init,
                             drums_param, drums_proc, drums_event, drums_reset};
