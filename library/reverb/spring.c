/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * SPDX-License-Identifier: GPL-3.0-or-later
 * Two springs of a reverb tank, driven by a valve.
 *
 * declare name "Spring Tank";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Two springs behind a valve driver: every echo is smeared into a chirp; drive them hard and they drip and splash.";
 * declare helix_class "reverb";
 * declare helix_module "org.openhelix.reverb.spring";
 * declare tags "reverb,spring,vintage,surf";
 *
 * After V. Valimaki, J. Parker, J. S. Abel, "Parametric spring reverberation effect", JAES 58, 2010: a
 * cascade of more than a hundred stretched allpasses inside a feedback delay holds treble back longer than
 * bass, up to the transition at 4 kHz, where a spring stops to carry.
 *
 * Nothing above 4 kHz passes, so 24 kHz is enough for the springs. They lie side by side in one block: even
 * samples belong to the first, odd ones to the second.
 */
#include <math.h>

#include "block.h"
#include "filter.h"

#define SPRINGS 2u
#define HALF    (DSP_BLOCK / SPRINGS)   /* samples of one spring in a block */
#define PER_HALF ((float)SPRINGS / (float)DSP_BLOCK)
#define STAGES  128u                    /* allpasses */
#define STRETCH (3u * SPRINGS)          /* samples in an allpass, of both springs */
#define WIRE    2048u                   /* samples in the delay of one spring, a power of two */
#define HIGHS   6u                      /* allpasses of the splash */
#define HIGH_STRETCH 3u
#define HIGH_WIRE    2048u
#define HIGH_DELAY   1291u

enum { P_DECAY, P_DWELL, P_DRIP, P_TONE, P_MIX, P_LEVEL, P_SPLASH, P_TENSION, P_LOW_CUT, P_WOBBLE, PARAMS };

/* A curve through random points, for the uneven motion of a spring. */
typedef struct { uint32_t seed; float phase, from, to; } wander;

typedef struct {
    float place, pass, wet;             /* what has been reached of delay, loop gain and output */
    float low, high;                    /* states of the loop's two filters */
    wander shake;
    float wire[WIRE];
} spring;

typedef struct {
    float v[PARAMS];
    uint32_t now;                       /* place in the delays */
    float dry, wet, splash, coef;
    float drive, undrive;
    filt cut, split[2], carry[SPRINGS][2], high_cut;
    float high_low;
    spring s[SPRINGS];
    float chain[STAGES][STRETCH];
    float tail[DSP_BLOCK];              /* what comes back from the springs */
    float high_chain[HIGHS][HIGH_STRETCH];
    float high_wire[HIGH_WIRE];
} tank;

static const blk_param params[PARAMS] = {
    [P_DECAY] = {0.5f, 5.0f, 2.2f, PF_SMOOTH},
    [P_DWELL] = {0.0f, 100.0f, 30.0f, PF_SMOOTH},
    [P_DRIP] = {0.0f, 100.0f, 60.0f, PF_SMOOTH},
    [P_TONE] = {1.5f, 4.0f, 3.6f, PF_SMOOTH},
    [P_MIX] = {0.0f, 100.0f, 30.0f, PF_SMOOTH},
    [P_LEVEL] = {-24.0f, 6.0f, 0.0f, PF_SMOOTH},
    [P_SPLASH] = {0.0f, 100.0f, 25.0f, PF_SMOOTH},
    [P_TENSION] = {0.0f, 100.0f, 50.0f, PF_SMOOTH},
    [P_LOW_CUT] = {20.0f, 800.0f, 160.0f, PF_SMOOTH},
    [P_WOBBLE] = {0.0f, 100.0f, 30.0f, PF_SMOOTH},
};

/* TRLC-LINKS: REQ-SND-833 */
static float clip(float limit, float x)
{
    return fmaxf(-limit, fminf(limit, x));
}

/* A bend like tanh (Pade), and a limiter that leaves normal levels alone and never exceeds 2. */
/* TRLC-LINKS: REQ-SND-833 */
static float bend(float x)
{
    float c = clip(3.0f, x);
    return c * (27.0f + c * c) / (27.0f + 9.0f * c * c);
}
/* TRLC-LINKS: REQ-SND-833 */
static float bound(float x)
{
    float c = clip(1.5f, 0.5f * x);
    return 2.0f * c * (1.0f - 0.14814815f * c * c);
}

/* n samples of x through an allpass of `stretch` samples, whose past is w: (a + z) / (1 + a z) with
 * z = the stretch. */
/* TRLC-LINKS: REQ-SND-833 */
static void allpass(float *restrict w, uint32_t stretch, float a, float *restrict x)
{
    float line[STRETCH + DSP_BLOCK];
    float *restrict now = line + stretch;
    for (uint32_t i = 0; i < stretch; i++)
        line[i] = w[i];
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        float old = now[(int32_t)i - (int32_t)stretch], new = x[i] - a * old;
        now[i] = new;
        x[i] = a * new + old;
    }
    for (uint32_t i = 0; i < stretch; i++)
        w[i] = line[DSP_BLOCK + i];
}

/* -1..1, `turns` cycles further. */
/* TRLC-LINKS: REQ-SND-833 */
static float stray(wander *w, float turns)
{
    float p;
    w->phase += turns;
    if (w->phase >= 1.0f) {
        w->phase -= 1.0f;
        w->from = w->to;
        w->seed = w->seed * 1103515245u + 12345u;
        w->to = (float)(int32_t)w->seed * 4.6566129e-10f;
    }
    p = w->phase;
    return w->from + (w->to - w->from) * p * p * (3.0f - 2.0f * p);
}

/* Samples of spring k's delay at rest. */
/* TRLC-LINKS: REQ-SND-833 */
static float length(const tank *t, uint32_t k)
{
    return (945.0f + 200.0f * (float)k) * (1.45f - 0.0075f * t->v[P_TENSION]);
}

/* Reads a block of spring k from its delay into the tail, through the filters of the loop. */
/* TRLC-LINKS: REQ-SND-833 */
static void unwind(tank *t, uint32_t k)
{
    spring *s = &t->s[k];
    float goal = length(t, k) + 0.1f * t->v[P_WOBBLE] * stray(&s->shake, 2.7f * DSP_BLOCK / DSP_FS_F);
    float d = s->place, glide = 0.1f * (goal - d) * PER_HALF, low = s->low, high = s->high;
    const float *wire = s->wire;
    float *y = t->tail + k;
    for (uint32_t i = 0; i < HALF; i++) {
        uint32_t whole, at;
        float a, b, x;
        d += glide;
        whole = (uint32_t)d;
        at = t->now + i - whole;
        a = wire[at & (WIRE - 1u)];
        b = wire[(at - 1u) & (WIRE - 1u)];
        x = a + (d - (float)whole) * (b - a);
        low += 0.0104f * (x - low);       /* takes 40 Hz and less away, */
        high += 0.88f * (x - low - high); /* and a little treble at each pass */
        y[SPRINGS * i] = high;
    }
    s->place = d;
    s->low = low;
    s->high = high;
}

/* The gain of a pass through spring k for the decay: 60 dB in that time, which the filters shorten. */
/* TRLC-LINKS: REQ-SND-833 */
static float pass(const tank *t, uint32_t k)
{
    float held = (float)STAGES * (float)STRETCH / (float)SPRINGS * (1.0f - t->coef) / (1.0f + t->coef);
    return -expf(-6.9077553f * (length(t, k) + held) / (DSP_FS_F / (float)SPRINGS * 1.05f * t->v[P_DECAY]));
}

/* Sends x and the returning tail through the allpasses into the delays. */
/* TRLC-LINKS: REQ-SND-833 */
static void wind(tank *t, const float *restrict x)
{
    float y[DSP_BLOCK];
    for (uint32_t k = 0; k < SPRINGS; k++) {
        float g = t->s[k].pass, g_step = (pass(t, k) - g) * PER_HALF;
        for (uint32_t i = k; i < DSP_BLOCK; i += SPRINGS) {
            g += g_step;
            y[i] = bound(x[i] + g * t->tail[i]);
        }
        t->s[k].pass = g;
    }
    for (uint32_t i = 0; i < STAGES; i++)
        allpass(t->chain[i], STRETCH, t->coef, y);
    for (uint32_t k = 0; k < SPRINGS; k++) {
        float *wire = t->s[k].wire + t->now;
        for (uint32_t i = 0; i < HALF; i++)
            wire[i] = y[SPRINGS * i + k];
    }
}

/* The second, high chirp: an echo of x of its own. */
/* TRLC-LINKS: REQ-SND-833 */
static void splash(tank *t, const float *x, float *y)
{
    uint32_t now = 2u * t->now, gone = now - HIGH_DELAY;
    float in[DSP_BLOCK], low = t->high_low;
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        y[i] = t->high_wire[(gone + i) & (HIGH_WIRE - 1u)];
    filt_run(&t->high_cut, y);
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        low += 0.6f * (y[i] - low);
        y[i] = low;
        in[i] = bound(x[i] - 0.55f * low);
    }
    t->high_low = low;
    for (uint32_t i = 0; i < HIGHS; i++)
        allpass(t->high_chain[i], HIGH_STRETCH, -0.6f, in);
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        t->high_wire[(now + i) & (HIGH_WIRE - 1u)] = in[i];
}

/* The springs' own sound at 48 kHz: spring k alone, with its images filtered out. */
/* TRLC-LINKS: REQ-SND-833 */
static void carry(tank *t, uint32_t k, float *y)
{
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        y[i] = 0.0f;
    for (uint32_t i = k; i < DSP_BLOCK; i += SPRINGS)
        y[i] = 2.0f * t->tail[i];
    filt_run(&t->carry[k][0], y);
    filt_run(&t->carry[k][1], y);
}

/* The valve: louder and more bent with Dwell, at about the same level. */
/* TRLC-LINKS: REQ-SND-833 */
static void drive(tank *t, float *x)
{
    float dwell = 0.01f * t->v[P_DWELL], g = 1.0f + 9.0f * dwell * dwell;
    filt_run(&t->cut, x);
    ramp_gain(x, &t->drive, g);
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        x[i] = bend(x[i] + 0.2f) - 0.19737f;
    ramp_gain(x, &t->undrive, 1.0f / sqrtf(g));
}

/* TRLC-LINKS: REQ-SND-833 */
static void tune(tank *t)
{
    filt_spec low = {FILT_LOWPASS, 1000.0f * t->v[P_TONE], 0.54f, 0.0f}, cut = {FILT_HIGHPASS, t->v[P_LOW_CUT], 0.7071f, 0.0f};
    filt_set(&t->cut, &cut);
    for (uint32_t k = 0; k < SPRINGS; k++) {
        low.q = 0.54f;
        filt_set(&t->carry[k][0], &low);
        low.q = 1.31f;
        filt_set(&t->carry[k][1], &low);
    }
}

/* Mixes the springs to both sides and the dry sound to them. */
/* TRLC-LINKS: REQ-SND-833 */
static void blend(tank *t, float *const *in, float (*y)[DSP_BLOCK], float *const *out)
{
    float level = from_db(t->v[P_LEVEL]), mix = 0.02f * t->v[P_MIX], dry = t->dry, wet = t->wet, high = t->splash;
    float dry_step = (level * fminf(1.0f, 2.0f - mix) - dry) / DSP_BLOCK;
    float wet_step = (0.75f * level * fminf(1.0f, mix) - wet) / DSP_BLOCK;
    float high_step = (0.01f * t->v[P_SPLASH] - high) / DSP_BLOCK;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        float a = y[0][i], b = y[1][i], c;
        dry += dry_step;
        wet += wet_step;
        high += high_step;
        c = high * y[2][i];
        out[0][i] = dry * in[0][i] + wet * bound(0.75f * a + 0.42f * b + c);
        out[1][i] = dry * in[1][i] + wet * bound(0.42f * a + 0.75f * b - c);
    }
    t->dry = dry;
    t->wet = wet;
    t->splash = high;
}

/* TRLC-LINKS: REQ-SND-833 */
static void process(void *state, float *const *in, float *const *out, uint32_t n)
{
    tank *t = state;
    float x[DSP_BLOCK], y[SPRINGS + 1u][DSP_BLOCK];
    (void)n; /* always DSP_BLOCK */
    t->coef += 0.1f * (0.12f + 0.005f * t->v[P_DRIP] - t->coef);
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        x[i] = 0.5f * (in[0][i] + in[1][i]);
    drive(t, x);
    splash(t, x, y[SPRINGS]);
    filt_run(&t->split[0], x);
    filt_run(&t->split[1], x);
    for (uint32_t k = 0; k < SPRINGS; k++) {
        unwind(t, k);
        carry(t, k, y[k]);
    }
    wind(t, x);
    t->now = (t->now + HALF) & (WIRE - 1u);
    blend(t, in, y, out);
}

/* TRLC-LINKS: REQ-SND-833 */
static void param(void *state, uint32_t i, float v)
{
    tank *t = state;
    t->v[i] = v;
    if (i == P_TONE || i == P_LOW_CUT) tune(t);
}

/* Silences the springs. */
/* TRLC-LINKS: REQ-SND-833 */
static void reset(void *state)
{
    tank *t = state;
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        t->tail[i] = 0.0f;
    for (uint32_t i = 0; i < HIGH_WIRE; i++)
        t->high_wire[i] = 0.0f;
    for (uint32_t k = 0; k < SPRINGS; k++)
        for (uint32_t i = 0; i < WIRE; i++)
            t->s[k].wire[i] = 0.0f;
    for (uint32_t i = 0; i < STAGES; i++)
        for (uint32_t j = 0; j < STRETCH; j++)
            t->chain[i][j] = 0.0f;
}

/* TRLC-LINKS: REQ-SND-833 */
static int init(void *state)
{
    static const filt_spec half[2] = {{FILT_LOWPASS, 5000.0f, 0.54f, 0.0f}, {FILT_LOWPASS, 5000.0f, 1.31f, 0.0f}};
    static const filt_spec high = {FILT_HIGHPASS, 2600.0f, 0.7071f, 0.0f};
    tank *t = state;
    for (uint32_t i = 0; i < PARAMS; i++)
        t->v[i] = params[i].def;
    for (uint32_t k = 0; k < SPRINGS; k++) {
        t->s[k].place = length(t, k);
        t->s[k].shake.seed = k + 1u;
        filt_set(&t->split[k], &half[k]);
    }
    filt_set(&t->high_cut, &high);
    tune(t);
    return 1;
}

const blk_class module_class = {
    .n_in = 2,
    .n_out = 2,
    .n_params = PARAMS,
    .params = params,
    .state_size = (uint32_t)sizeof(tank),
    .init = init,
    .param = param,
    .process = process,
    .reset = reset,
};
