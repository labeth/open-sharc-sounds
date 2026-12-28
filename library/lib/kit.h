/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * The drum kits: one engine that plays tables. A drum is a list of modes (damped sines that a stroke
 * excites), bursts (a source of noise under an envelope) and tones (sines whose pitch falls), then an
 * overload if it has one. drums.h has the drums, a kit's own file says which of them it has.
 *
 * Own code; sources: N. Fletcher, T. Rossing, "The physics of musical instruments", ch. 18-20 (modes of
 * membranes with an air load, plates, cymbals); K. Werner, J. Abel, J. Smith, DAFx-14 (a bridged-T drum: a
 * sine whose pitch and level fall after a pulse); A. Simper, "Linear trapezoidal state variable filter", 2013.
 *
 * A kit includes drums.h, defines `drums_of_kit`, `kit` (a kit_def), PADS, the notes, and KICK_CLICK,
 * SNARE_SNAP and HAT_TONE, the defaults of these knobs, and then includes this file. */
#ifndef KIT_H
#define KIT_H

#include <math.h>
#include "drums.h"

/* Room for the parts of all drums of a kit, and for one more drum with every part that it can have */
#define MODES 272u
#define BURSTS 80u
#define TONES 20u
#define DRUMS 48u
#define SQUARES 6u
#define STROKES 2u           /* drums that are struck in one block; the others wait for the next */
#define LINES 4u             /* of the room */
#define LINE_WORDS 4096u
#define SILENT 1e-5f         /* a drum under this level stops */
#define STEP (6.28318531f / DSP_FS_F)


enum { K_LEVEL, K_TUNE, K_DECAY, K_PAN, K_OWN, KNOBS };

#define LEVEL(def) { -40.0f, 6.0f, def, 0u }
#define TUNE { -12.0f, 12.0f, 0.0f, 0u }
#define KNOB(def) { 0.0f, 10.0f, def, 0u }
#define PAN(def) { -10.0f, 10.0f, def, 0u }

static const blk_param params[] = {
    LEVEL(0.0f), TUNE, KNOB(5.0f), KNOB(KICK_CLICK), PAN(0.0f),
    LEVEL(0.0f), TUNE, KNOB(5.0f), KNOB(SNARE_SNAP), PAN(0.5f),
    LEVEL(-3.0f), TUNE, KNOB(5.0f), PAN(1.0f),
    LEVEL(-2.0f), TUNE, KNOB(5.0f), PAN(-1.5f),
    LEVEL(-4.0f), TUNE, KNOB(5.0f), KNOB(HAT_TONE), PAN(3.0f),
    LEVEL(0.0f), TUNE, KNOB(5.0f), PAN(0.0f),
    LEVEL(-4.0f), TUNE, KNOB(5.0f), PAN(-5.0f),
    LEVEL(-5.0f), TUNE, KNOB(5.0f), PAN(5.0f),
    LEVEL(-3.0f), TUNE, KNOB(5.0f), PAN(-4.0f),
};
#define PARAMS COUNT(params)

/* Where each page begins among the parameters; its own knob, if there is one, is the fourth. */
static const uint32_t page[GROUPS + 1] = { 0u, 5u, 10u, 14u, 18u, 23u, 27u, 31u, 35u, 39u };

typedef struct source {
    float g, damp, a1;       /* of the band filter */
    float low, high;         /* coefficients of the one-pole filters */
    float s1, s2, h1, h2, l1;
    float gate;              /* its phase */
    float phase[SQUARES];
    uint32_t ready;          /* 1 + the block that x belongs to */
    float x[DSP_BLOCK];
} source;

/* The parts of a drum lie in the arrays of the kit from these places on. */
typedef struct drum {
    uint32_t mode, burst, tone;
    uint32_t n_modes, n_bursts, n_tones;
    uint32_t sounds;
    float struck;            /* the velocity that waits, 0 for none */
    float vel;               /* the last one */
    float left, right;       /* gains, on their way to the page's */
    float held, damp;        /* a factor on everything, and what it falls by after a stop */
    float last;              /* of the sampler */
    uint32_t phase;
} drum;

typedef struct drums {
    float p[KNOBS * GROUPS];
    float tune[GROUPS], longer[GROUPS], loud[GROUPS];
    float y[MODES], d[MODES], a[MODES], b[MODES], half[MODES];
    float env[BURSTS], swell[BURSTS], fall[BURSTS], rise[BURSTS], late[BURSTS];
    uint32_t wait[BURSTS];
    float turn[TONES], wobble[TONES], height[TONES], high[TONES];
    float loud_fall[TONES], high_fall[TONES];
    drum drum[DRUMS];
    source source[COUNT(sources)];
    uint32_t turned;         /* a bit for each page whose controls have moved, */
    uint32_t stale, todo;    /* then the next drum that has to follow, and how many still have to */
    uint32_t block, seed;
    float white[DSP_BLOCK];
    float dull[2], dull_gain;
    float line[LINE_WORDS], low[LINES], under;
    uint32_t at[LINES];
} drums;

/* ---- small things ---- */

/* TRLC-LINKS: REQ-SND-875 */
static float clampf(float x, float lo, float hi)
{
    return x < lo ? lo : (x > hi ? hi : x);
}

/* TRLC-LINKS: REQ-SND-888 */
static float semitones(float x) { return expf(0.0577622650f * x); }

/* TRLC-LINKS: REQ-SND-888 */
static float decibels(float x) { return expf(0.115129255f * x); }

/* What is left after one sample of a fall by 60 dB in t60 seconds */
/* TRLC-LINKS: REQ-SND-875 */
static float faded(float t60)
{
    float x = 6.9078f / (DSP_FS_F * (t60 > 0.001f ? t60 : 0.001f));
    return 1.0f - x * (1.0f - x * (0.5f - x * 0.1666667f));
}

/* TRLC-LINKS: REQ-SND-875 */
static float overload(float x)
{
    float c = clampf(x, -3.0f, 3.0f);
    return c * (27.0f + c * c) / (27.0f + 9.0f * c * c);
}

/* Sine of a phase in turns, 0..1; error under 6e-7 */
/* TRLC-LINKS: REQ-SND-875 */
static float sine(float p)
{
    float q = p < 0.25f ? p + 0.75f : p - 0.25f;
    float y = fabsf(q - 0.5f) - 0.25f;
    float z = y * y;
    return y * (6.28316395f + z * (-41.33713f + z * (81.3403718f - z * 70.9897796f)));
}

/* A number in -1..1, another one each time: no player hits twice the same */
/* TRLC-LINKS: REQ-SND-875 */
static float chance(drums *k)
{
    k->seed = k->seed * 1103515245u + 12345u;
    return (float)(int32_t)k->seed * 4.656612875e-10f;
}

/* TRLC-LINKS: REQ-SND-888 */
static float own_knob(const drums *k, uint32_t group)
{
    return 0.1f * k->p[group * KNOBS + K_OWN];
}

/* Where a drum's parts begin, and how many it has. soundc proves that every access stays in the sound's memory
 * from what is written beside it, so these limits stand here although parts_place keeps them. */
/* TRLC-LINKS: REQ-SND-875 */
static uint32_t at_most(uint32_t x, uint32_t most) { return x < most ? x : most; }

/* TRLC-LINKS: REQ-SND-875 */
static uint32_t mode_at(const drum *v) { return at_most(v->mode, MODES - MOST_MODES); }

/* TRLC-LINKS: REQ-SND-875 */
static uint32_t modes_of(const drum *v) { return at_most(v->n_modes, MOST_MODES); }

/* TRLC-LINKS: REQ-SND-875 */
static uint32_t burst_at(const drum *v) { return at_most(v->burst, BURSTS - MOST_BURSTS); }

/* TRLC-LINKS: REQ-SND-875 */
static uint32_t bursts_of(const drum *v) { return at_most(v->n_bursts, MOST_BURSTS); }

/* TRLC-LINKS: REQ-SND-875 */
static uint32_t tone_at(const drum *v) { return at_most(v->tone, TONES - MOST_TONES); }

/* TRLC-LINKS: REQ-SND-875 */
static uint32_t tones_of(const drum *v) { return at_most(v->n_tones, MOST_TONES); }

/* ---- sources ---- */

/* TRLC-LINKS: REQ-SND-875 */
static float one_pole(float f)
{
    float w = clampf(f, 1.0f, 17000.0f) * (0.5f * STEP);
    float z = w * w;
    float g = w * (15.0f - z) / (15.0f - 6.0f * z);
    return g / (1.0f + g);
}

/* TRLC-LINKS: REQ-SND-875, REQ-SND-888 */
static void source_set(const drums *k, source *s, const source_def *is)
{
    float tune = k->tune[is->group];
    float w = clampf(is->f * tune, 20.0f, 17000.0f) * (0.5f * STEP);
    float z = w * w;
    s->g = w * (15.0f - z) / (15.0f - 6.0f * z);
    s->damp = is->q;
    s->a1 = 1.0f / (1.0f + s->g * (s->g + s->damp));
    s->low = is->low > 0.0f ? one_pole(is->low * tune) : 0.0f;
    s->high = is->high > 0.0f ? one_pole(is->high * tune) : 0.0f;
}

/* White noise, or six square waves of unrelated pitch, the metal of analogue cymbals. They alias: more metal */
/* TRLC-LINKS: REQ-SND-875 */
static void raw_run(const drums *k, source *s, const source_def *is)
{
    static const float ratio[SQUARES] = { 1.0f, 1.342f, 1.2312f, 1.6532f, 1.9523f, 2.1523f };
    uint32_t i;
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) s->x[t] = is->raw == METAL ? 0.0f : k->white[t];
    if (is->raw != METAL) return;
    for (i = 0u; i < SQUARES; i++) {
        float p = s->phase[i];
        const float dt = 540.0f / DSP_FS_F * ratio[i] * k->tune[is->group];
        for (t = 0u; t < DSP_BLOCK; t++) {
            p += dt;
            if (p >= 1.0f) p -= 1.0f;
            s->x[t] += p < 0.5f ? 0.3f : -0.3f;
        }
        s->phase[i] = p;
    }
}

/* TRLC-LINKS: REQ-SND-875 */
static void gate_run(source *s, float dt)
{
    float p = s->gate;
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        p += dt;
        if (p >= 1.0f) p -= 1.0f;
        if (p > 0.3f) s->x[t] = 0.0f;
    }
    s->gate = p;
}

/* TRLC-LINKS: REQ-SND-875 */
static void band_run(source *s)
{
    const float g = s->g, a1 = s->a1, damp = s->damp;
    float s1 = s->s1, s2 = s->s2;
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        float band = a1 * (s1 + g * (s->x[t] - s2));
        float low = s2 + g * band;
        s1 = 2.0f * band - s1;
        s2 = 2.0f * low - s2;
        s->x[t] = damp * band;
    }
    s->s1 = s1;
    s->s2 = s2;
}

/* Two high-passes of one pole */
/* TRLC-LINKS: REQ-SND-875 */
static void low_cut_run(source *s)
{
    const float g = s->low;
    float h1 = s->h1, h2 = s->h2;
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        float v = (s->x[t] - h1) * g;
        float x = s->x[t] - v - h1;
        h1 += 2.0f * v;
        v = (x - h2) * g;
        s->x[t] = x - v - h2;
        h2 += 2.0f * v;
    }
    s->h1 = h1;
    s->h2 = h2;
}

/* TRLC-LINKS: REQ-SND-875 */
static void high_cut_run(source *s)
{
    const float g = s->high;
    float l1 = s->l1;
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        float v = (s->x[t] - l1) * g;
        s->x[t] = v + l1;
        l1 += 2.0f * v;
    }
    s->l1 = l1;
}

/* This block of a source; it is made once, for the first burst that asks. */
/* TRLC-LINKS: REQ-SND-875 */
static const float *source_run(drums *k, uint32_t i)
{
    source *s = &k->source[i];
    const source_def *is = &sources[i];
    if (s->ready == k->block + 1u) return s->x;
    s->ready = k->block + 1u;
    raw_run(k, s, is);
    if (is->gate > 0.0f) gate_run(s, is->gate / DSP_FS_F);
    if (is->f > 0.0f) band_run(s);
    if (is->low > 0.0f) low_cut_run(s);
    if (is->high > 0.0f) high_cut_run(s);
    return s->x;
}

/* ---- a drum's coefficients ---- */

/* Gives a sounding mode another decay r and pitch, half = sin(w / 2): it goes on from its y at the phase and with the
 * strength that it had. A step d kept as it was would give energy to it each time that a knob moves. */
/* TRLC-LINKS: REQ-SND-875, REQ-SND-888 */
static void mode_retune(drums *k, uint32_t m, float r, float half)
{
    const float y = k->y[m], before = k->half[m], rise = 2.0f * half * sqrtf(1.0f - half * half);
    float side;
    if (y == 0.0f && k->d[m] == 0.0f) return;
    side = (sqrtf(k->a[m]) * (y - k->d[m]) - y * (1.0f - 2.0f * before * before)) / (2.0f * before * sqrtf(1.0f - before * before));
    k->d[m] = y - (y * (1.0f - 2.0f * half * half) + side * rise) / r;
}

/* TRLC-LINKS: REQ-SND-875, REQ-SND-888 */
static void modes_set(drums *k, const drum_def *is, const drum *v)
{
    float pitch = k->tune[is->group] * is->pitch;
    float longer = k->longer[is->group] * is->length;
    const uint32_t n = modes_of(v);
    uint32_t i;
    if (is->modes == 0) return;
    for (i = 0u; i < n; i++) {
        uint32_t m = at_most(mode_at(v) + i, MODES - 1u);
        float half = sinf(clampf(is->modes[i].f * pitch, 20.0f, 17000.0f) * (0.5f * STEP));
        float r = faded(is->modes[i].t60 * longer);
        float loss = 1.0f - r;
        mode_retune(k, m, r, half);
        k->half[m] = half;
        k->a[m] = r * r;
        k->b[m] = loss * loss + 4.0f * r * half * half;
    }
}

/* TRLC-LINKS: REQ-SND-875, REQ-SND-888 */
static void bursts_set(drums *k, const drum_def *is, const drum *v)
{
    float longer = k->longer[is->group] * is->length;
    const uint32_t n = bursts_of(v);
    uint32_t i;
    if (is->bursts == 0) return;
    for (i = 0u; i < n; i++) {
        const burst_def *b = &is->bursts[i];
        k->fall[burst_at(v) + i] = faded(b->t60 * (b->t60 > 0.03f ? longer : 1.0f));  /* the stick's own noise stays */
        k->rise[burst_at(v) + i] = b->rise > 0.0f ? 1.0f / (1.0f + 0.4f * 48.0f * b->rise) : 1.0f;
    }
}

/* TRLC-LINKS: REQ-SND-875, REQ-SND-888 */
static void tones_set(drums *k, const drum_def *is, const drum *v)
{
    float longer = k->longer[is->group] * is->length;
    const uint32_t n = tones_of(v);
    uint32_t i;
    if (is->tones == 0) return;
    for (i = 0u; i < n; i++) {
        k->loud_fall[tone_at(v) + i] = faded(is->tones[i].t60 * longer);
        k->high_fall[tone_at(v) + i] = faded(is->tones[i].bend);
    }
}

/* A page's level is off at its left end. */
/* TRLC-LINKS: REQ-SND-888 */
static void page_set(drums *k, uint32_t group)
{
    const float *p = &k->p[group * KNOBS];
    uint32_t i;
    k->tune[group] = semitones(p[K_TUNE]);
    k->longer[group] = semitones((p[K_DECAY] - 5.0f) * 5.5f);     /* a fifth to five times */
    k->loud[group] = p[K_LEVEL] > -40.0f ? decibels(p[K_LEVEL]) : 0.0f;
    for (i = 0u; i < COUNT(sources); i++) {
        if (sources[i].group == group) source_set(k, &k->source[i], &sources[i]);
    }
}

/* One page or one drum a block follows the controls: a preset moves them all, and would take the time of a
 * block at once. */
/* TRLC-LINKS: REQ-SND-887, REQ-SND-888 */
static void renew(drums *k)
{
    uint32_t i = at_most(k->stale, COUNT(drums_of_kit) - 1u);
    const drum_def *is = &drums_of_kit[i];
    uint32_t group = 0u;
    while (group < GROUPS && (k->turned >> group & 1u) == 0u) group++;
    if (group < GROUPS) {
        k->turned &= ~(1u << group);
        page_set(k, group);
        k->todo = COUNT(drums_of_kit);
        return;
    }
    if (k->todo == 0u) return;
    modes_set(k, is, &k->drum[i]);
    bursts_set(k, is, &k->drum[i]);
    tones_set(k, is, &k->drum[i]);
    k->stale = i + 1u < COUNT(drums_of_kit) ? i + 1u : 0u;
    k->todo--;
}

/* ---- strokes ---- */

/* How much of a mode a contact of `turns` turns leaves: a raised cosine's spectrum without its gaps */
/* TRLC-LINKS: REQ-SND-872, REQ-SND-875 */
static float softened(float turns)
{
    float z = turns * turns;
    return 1.0f / (1.0f + z * (0.9f + 0.6f * z));
}

/* TRLC-LINKS: REQ-SND-872, REQ-SND-875 */
static void modes_strike(drums *k, const drum_def *is, const drum *v)
{
    float own = own_knob(k, is->group);
    float stick = 0.001f * is->contact * (1.5f - 0.8f * v->vel) * is->pitch;
    float other = 0.35f * chance(k);                          /* another place of the skin or the plate */
    const uint32_t n = modes_of(v);
    uint32_t i;
    if (is->modes == 0) return;
    for (i = 0u; i < n; i++) {
        const mode_def *m = &is->modes[i];
        float half = k->half[mode_at(v) + i];
        float g = (m->g + m->own * own) * is->level * v->vel * softened(m->f * stick);
        if (i > 0u) g *= 1.0f + ((i & 1u) != 0u ? other : -other);
        k->d[mode_at(v) + i] += 2.0f * g * half * sqrtf(1.0f - half * half);
    }
}

/* TRLC-LINKS: REQ-SND-872, REQ-SND-875 */
static void bursts_strike(drums *k, const drum_def *is, const drum *v)
{
    float own = own_knob(k, is->group);
    const uint32_t n = bursts_of(v);
    uint32_t i;
    if (is->bursts == 0) return;
    for (i = 0u; i < n; i++) {
        const burst_def *b = &is->bursts[i];
        float g = (b->g + b->own * own) * is->level * v->vel * (1.0f - b->hard * (1.0f - v->vel));
        k->late[burst_at(v) + i] = g * (1.0f + 0.1f * chance(k));
        k->wait[burst_at(v) + i] = 1u + (uint32_t)(b->after * (48.0f / DSP_BLOCK) + 0.5f);
    }
}

/* A sine that still sounds goes on from where it is: to start it again would be a click. */
/* TRLC-LINKS: REQ-SND-872, REQ-SND-875 */
static void tones_strike(drums *k, const drum_def *is, const drum *v)
{
    const uint32_t n = tones_of(v);
    uint32_t i;
    if (is->tones == 0) return;
    for (i = 0u; i < n; i++) {
        uint32_t m = tone_at(v) + i;
        float g = is->tones[i].g * is->level * v->vel;
        if (k->height[m] < 0.02f * g) k->turn[m] = k->wobble[m] = 0.0f;
        if (k->height[m] < g) k->height[m] = g;
        k->high[m] = 1.0f;
    }
}

/* TRLC-LINKS: REQ-SND-875 */
static void strike(drums *k, uint32_t i)
{
    const drum_def *is = &drums_of_kit[i];
    drum *v = &k->drum[i];
    v->vel = clampf(v->struck * (1.0f + 0.05f * chance(k)), 0.0f, 1.0f);
    v->struck = 0.0f;
    v->sounds = 1u;
    v->held = v->damp = 1.0f;
    modes_strike(k, is, v);
    bursts_strike(k, is, v);
    tones_strike(k, is, v);
    if (is->stops != 0u) k->drum[is->stops - 1u].damp = 0.9945f;    /* silent after 26 ms */
}

/* TRLC-LINKS: REQ-SND-875, REQ-SND-887 */
static void strokes_run(drums *k)
{
    uint32_t i;
    uint32_t n = 0u;
    for (i = 0u; i < COUNT(drums_of_kit) && n < STROKES; i++) {
        if (k->drum[i].struck <= 0.0f) continue;
        strike(k, i);
        n++;
    }
}

/* ---- a block of a drum ---- */

/* TRLC-LINKS: REQ-SND-875 */
static void modes_run(drums *k, uint32_t m, float *restrict x)
{
    float y = k->y[m], d = k->d[m], y2 = k->y[m + 1u], d2 = k->d[m + 1u];
    const float a = k->a[m], b = k->b[m], a2 = k->a[m + 1u], b2 = k->b[m + 1u];
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        d = a * d - b * y;
        d2 = a2 * d2 - b2 * y2;
        y += d;
        y2 += d2;
        x[t] += y + y2;
    }
    k->y[m] = y;
    k->d[m] = d;
    k->y[m + 1u] = y2;
    k->d[m + 1u] = d2;
}

/* TRLC-LINKS: REQ-SND-875 */
static void burst_run(drums *k, uint32_t m, const float *restrict from, float *restrict x)
{
    const float fall = k->fall[m], rise = k->rise[m];
    float env = k->env[m], swell = k->swell[m];
    uint32_t t;
    if (k->wait[m] != 0u) {
        k->wait[m]--;
        if (k->wait[m] == 0u && env < k->late[m]) env = k->late[m];
    }
    for (t = 0u; t < DSP_BLOCK; t++) {
        env *= fall;
        swell += rise * (env - swell);
        x[t] += swell * from[t];
    }
    k->env[m] = env;
    k->swell[m] = swell;
}

/* TRLC-LINKS: REQ-SND-875 */
static float phase_on(float p, float dt)
{
    float q = p + dt;
    return q >= 1.0f ? q - 1.0f : q;
}

/* TRLC-LINKS: REQ-SND-875 */
static void tones_run(drums *k, const drum_def *is, const drum *v, float *restrict x)
{
    const float pitch = is->pitch * k->tune[is->group];
    const uint32_t n = tones_of(v);
    uint32_t i;
    uint32_t t;
    if (is->tones == 0) return;
    for (i = 0u; i < n; i++) {
        const tone_def *a = &is->tones[i];
        const uint32_t m = tone_at(v) + i;
        const float dt = a->f * pitch / DSP_FS_F;
        float p = k->turn[m], q = k->wobble[m], loud = k->height[m], high = k->high[m];
        for (t = 0u; t < DSP_BLOCK; t++) {
            float now = dt * (1.0f + a->drop * high);
            float at = p + 2.0f + a->depth * high * sine(q);
            float on = now * a->ratio;
            x[t] += loud * sine(at - (float)(int32_t)at);
            q = phase_on(q, on - (float)(int32_t)on);
            p = phase_on(p, now);
            loud *= k->loud_fall[m];
            high *= k->high_fall[m];
        }
        k->turn[m] = p;
        k->wobble[m] = q;
        k->height[m] = loud;
        k->high[m] = high;
    }
}

/* Overload, and the coarse steps and the held rate of an early sampler, which aliases by design */
/* TRLC-LINKS: REQ-SND-875 */
static void shape_run(drums *k, const drum_def *is, drum *v, float *restrict x)
{
    float drive = is->drive + is->drive_own * own_knob(k, is->group);
    float out = 1.0f - is->touch * (1.0f - v->vel);
    uint32_t t;
    if (drive > 0.0f) {
        for (t = 0u; t < DSP_BLOCK; t++) x[t] = out * overload(drive * x[t]);
    }
    if (is->steps <= 0.0f) return;
    for (t = 0u; t < DSP_BLOCK; t++) {
        if (v->phase == 0u) v->last = (float)(int32_t)(x[t] * is->steps + (x[t] < 0.0f ? -0.5f : 0.5f)) / is->steps;
        v->phase = v->phase < 2u ? v->phase + 1u : 0u;
        x[t] = v->last;
    }
}

/* All parts of a drum, dry and in the middle */
/* TRLC-LINKS: REQ-SND-875 */
static void parts_run(drums *k, const drum_def *is, const drum *v, float *restrict x)
{
    const uint32_t modes = modes_of(v), bursts = bursts_of(v);
    uint32_t i;
    for (i = 0u; i < modes; i += 2u) modes_run(k, at_most(mode_at(v) + i, MODES - 2u), x);
    for (i = 0u; i < bursts && is->bursts != 0; i++) burst_run(k, at_most(burst_at(v) + i, BURSTS - 1u), source_run(k, is->bursts[i].source), x);
    tones_run(k, is, v, x);
}

/* A drum that nothing is heard of forgets what it was playing. */
/* TRLC-LINKS: REQ-SND-871, REQ-SND-887 */
static void rest(drums *k, drum *v)
{
    v->sounds = 0u;
    mem_zero(&k->y[mode_at(v)], modes_of(v));
    mem_zero(&k->d[mode_at(v)], modes_of(v));
    mem_zero(&k->env[burst_at(v)], bursts_of(v));
    mem_zero(&k->swell[burst_at(v)], bursts_of(v));
    mem_zero(&k->wait[burst_at(v)], bursts_of(v));
    mem_zero(&k->height[tone_at(v)], tones_of(v));
}

/* A burst that waits, or whose source has a gap just now, still has something to say. */
/* TRLC-LINKS: REQ-SND-875 */
static uint32_t goes_on(const drums *k, const drum *v)
{
    const uint32_t n = bursts_of(v);
    uint32_t i;
    for (i = 0u; i < n; i++) {
        if (k->wait[burst_at(v) + i] != 0u || k->env[burst_at(v) + i] > SILENT) return 1u;
    }
    return 0u;
}

/* The drum at its place in the mix. The gains glide over the block, so no knob is heard to jump. */
/* TRLC-LINKS: REQ-SND-871, REQ-SND-875 */
static float mix(drums *k, uint32_t i, const float *restrict x, float *const *out)
{
    const drum_def *is = &drums_of_kit[i];
    drum *v = &k->drum[i];
    float p = clampf(0.049f * (k->p[is->group * KNOBS + K_PAN] + is->place), -0.49f, 0.49f);
    float g = k->loud[is->group];
    float l = v->left, r = v->right;
    const float dl = (g * sqrtf(0.5f - p) - l) * (1.0f / DSP_BLOCK), dr = (g * sqrtf(0.5f + p) - r) * (1.0f / DSP_BLOCK);
    float held = v->held, peak = 0.0f;
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        float y = held * x[t];
        held *= v->damp;
        l += dl;
        r += dr;
        out[0][t] += l * y;
        out[1][t] += r * y;
        if (fabsf(y) > peak) peak = fabsf(y);
    }
    v->held = held;
    v->left = l;
    v->right = r;
    return peak;
}

/* TRLC-LINKS: REQ-SND-875, REQ-SND-887 */
static void drum_run(drums *k, uint32_t i, float *const *out)
{
    const drum_def *is = &drums_of_kit[i];
    drum *v = &k->drum[i];
    float x[DSP_BLOCK] = { 0.0f };
    if (v->sounds == 0u) return;
    parts_run(k, is, v, x);
    shape_run(k, is, v, x);
    if (mix(k, i, x, out) < SILENT && goes_on(k, v) == 0u) rest(k, v);
}

/* ---- the mix ---- */

/* Four lines that feed each other (a Hadamard matrix; J.-M. Jot, A. Chaigne, AES 90, 1991): a room. It gets
 * little under 400 Hz, where its few resonances would stand apart and pull single drums to a side. */
/* TRLC-LINKS: REQ-SND-875 */
static void room_run(drums *k, float *const *out)
{
    static const uint32_t from[LINES] = { 0u, 743u, 1636u, 2703u };
    static const uint32_t length[LINES] = { 743u, 893u, 1067u, 1297u };
    uint32_t t;
    uint32_t i;
    for (t = 0u; t < DSP_BLOCK; t++) {
        float x[LINES], m[LINES];
        uint32_t at[LINES];
        float in = 0.5f * (out[0][t] + out[1][t]);
        k->under += 400.0f * STEP * (in - k->under);
        in -= k->under;
        for (i = 0u; i < LINES; i++) {
            at[i] = from[i] + (k->at[i] < length[i] ? k->at[i] : 0u);
            x[i] = k->line[at[i]];
        }
        m[0] = x[0] + x[1] + x[2] + x[3];
        m[1] = x[0] - x[1] + x[2] - x[3];
        m[2] = x[0] + x[1] - x[2] - x[3];
        m[3] = x[0] - x[1] - x[2] + x[3];
        for (i = 0u; i < LINES; i++) {
            k->low[i] += 0.45f * (in + 0.43f * m[i] - k->low[i]);
            k->line[at[i]] = k->low[i];
            k->at[i] = at[i] - from[i] + 1u;
        }
        out[0][t] += kit.room * (x[0] - x[2]);
        out[1][t] += kit.room * (x[1] - x[3]);
    }
}

/* TRLC-LINKS: REQ-SND-875 */
static void bus_run(drums *k, uint32_t side, float *restrict x)
{
    uint32_t t;
    if (kit.dull > 0.0f) {
        float low = k->dull[side];
        for (t = 0u; t < DSP_BLOCK; t++) {
            low += k->dull_gain * (x[t] - low);
            x[t] = low;
        }
        k->dull[side] = low;
    }
    if (kit.drive > 0.0f) {
        for (t = 0u; t < DSP_BLOCK; t++) x[t] = overload(kit.drive * x[t]);
    }
    for (t = 0u; t < DSP_BLOCK; t++) x[t] *= kit.level;
}

/* ---- the module ---- */

/* TRLC-LINKS: REQ-SND-875 */
static void process(void *st, float *const *in, float *const *out, uint32_t n)
{
    drums *k = st;
    uint32_t i;
    uint32_t t;
    (void)in;
    for (t = 0u; t < n; t++) {
        k->white[t] = chance(k);
        out[0][t] = out[1][t] = 0.0f;
    }
    renew(k);
    strokes_run(k);
    for (i = 0u; i < COUNT(drums_of_kit); i++) drum_run(k, i, out);
    if (kit.room > 0.0f) room_run(k, out);
    bus_run(k, 0u, out[0]);
    bus_run(k, 1u, out[1]);
    k->block++;
}

/* TRLC-LINKS: REQ-SND-875 */
static void event(void *st, uint32_t kind, const uint32_t *a, uint32_t n)
{
    drums *k = st;
    uint32_t i;
    if (kind != EV_NOTE_ON || n < 2u) return;
    for (i = 0u; i < COUNT(PADS); i++) {
        if (PADS[i].note == a[0]) k->drum[PADS[i].drum].struck = hf01(a[1]);
    }
}

/* TRLC-LINKS: REQ-SND-888 */
static void param(void *st, uint32_t idx, float v)
{
    drums *k = st;
    uint32_t group = 0u;
    uint32_t knob;
    while (group < GROUPS && idx >= page[group + 1u]) group++;
    if (group >= GROUPS) return;
    knob = idx - page[group];
    if (page[group + 1u] - page[group] == KNOBS) knob = knob == 3u ? K_OWN : (knob == 4u ? K_PAN : knob);
    if (knob >= KNOBS) return;
    k->p[group * KNOBS + knob] = v;
    k->turned |= 1u << group;
}

/* TRLC-LINKS: REQ-SND-871 */
static void reset(void *st)
{
    drums *k = st;
    uint32_t i;
    for (i = 0u; i < COUNT(drums_of_kit); i++) {
        k->drum[i].struck = 0.0f;
        rest(k, &k->drum[i]);
    }
    mem_zero(k->line, LINE_WORDS);
    mem_zero(k->low, LINES);
    k->under = 0.0f;
    mem_zero(k->dull, 2u);
}

/* TRLC-LINKS: REQ-SND-875 */
static void parts_count(const drum_def *is, drum *v)
{
    uint32_t n;
    for (n = 0u; n < MOST_MODES && is->modes != 0 && is->modes[n].t60 > 0.0f; n++) { }
    v->n_modes = n;
    for (n = 0u; n < MOST_BURSTS && is->bursts != 0 && is->bursts[n].t60 > 0.0f; n++) { }
    v->n_bursts = n;
    for (n = 0u; n < MOST_TONES && is->tones != 0 && is->tones[n].t60 > 0.0f; n++) { }
    v->n_tones = n;
}

/* Gives each drum its parts of the arrays; 0 if a kit has more than they hold. */
/* TRLC-LINKS: REQ-SND-875 */
static int parts_place(drums *k)
{
    uint32_t i;
    uint32_t mode = 0u;
    uint32_t burst = 0u;
    uint32_t tone = 0u;
    for (i = 0u; i < COUNT(drums_of_kit); i++) {
        drum *v = &k->drum[i];
        parts_count(&drums_of_kit[i], v);
        if (mode > MODES - MOST_MODES || burst > BURSTS - MOST_BURSTS || tone > TONES - MOST_TONES) return 0;
        v->mode = mode;
        v->burst = burst;
        v->tone = tone;
        mode += (v->n_modes + 1u) & ~1u;
        burst += v->n_bursts;
        tone += v->n_tones;
    }
    return 1;
}

/* TRLC-LINKS: REQ-SND-875 */
static int init(void *st)
{
    drums *k = st;
    uint32_t i;
    if (COUNT(drums_of_kit) > DRUMS || parts_place(k) == 0) return 0;
    k->seed = 1u;
    k->dull_gain = 1.0f - expf(-STEP * kit.dull);
    for (i = 0u; i < PARAMS; i++) param(st, i, params[i].def);
    while (k->turned != 0u || k->todo != 0u) renew(k);
    reset(st);
    return 1;
}

const blk_class module_class = {
    .n_in = 0u,
    .n_out = 2u,
    .n_params = PARAMS,
    .params = params,
    .state_size = sizeof(drums),
    .init = init,
    .param = param,
    .process = process,
    .event = event,
    .reset = reset,
};

#endif
