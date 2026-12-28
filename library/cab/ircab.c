/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * SPDX-License-Identifier: GPL-3.0-or-later
 * A cabinet from an impulse response of the user's library, by direct convolution.
 *
 * declare name "Your Cabinet";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Plays your own impulse response, up to 40 ms, without latency; a general speaker voice until one is chosen";
 * declare helix_class "cab";
 * declare helix_module "org.openhelix.cab.ircab";
 * declare tags "cab,ir,convolution";
 * declare helix_ir_samples "1920";
 *
 * A response is chosen with a new graph and read in idle(), a slice per call, before that graph goes live, so
 * that it plays from the first block. A new Length, or a response that is taken away, changes a playing
 * cabinet: it is read again after the old one has faded out. Each starts on an empty history.
 * Its energy where a guitar is strongest, 100 to 300 Hz, is normalised: a response then plays as loud as the
 * cabinets of the library, whatever its level and however bright it is.
 */
#define ACCFIR_TAPS 1920u           /* 40 ms */
#include "accfir.h"
#include "block.h"
#include "filter.h"

#define TAPS     ACCFIR_TAPS
#define SLICE    128u               /* taps read per call of idle() */
#define VOICES   5u
#define ENERGY   0.085f             /* gain that makes a response as loud as the other cabinets */
#define TO_300HZ 0.03851f           /* one-pole coefficients: 1 - exp(-2 pi f / 48000) */
#define TO_100HZ 0.01300f
#define VOICE_DB (-3.4f)            /* the same for the voice without a response */

enum { P_IR, P_LOW, P_HIGH, P_LEVEL, P_MIX, P_LENGTH, PARAMS };
#define SETTLE   2u                 /* blocks until the accelerator is done with the old taps */
typedef enum { WAIT, READ, PLAY } phase; /* WAIT: silent, for idle() to begin */

typedef struct {
    float v[PARAMS];
    accfir fir;
    phase now;
    uint32_t reload, retune, busy, taps, at; /* busy: blocks to settle; taps in use (0: the voice); next one to read */
    float fade, energy, under[2], norm, wet, dry; /* fade: 8 / taps; under: what is below 300 and 100 Hz */
    filt low, high, voice[VOICES];
} ircab;

static const blk_param params[PARAMS] = {
    [P_IR] = {0.0f, 65535.0f, 0.0f, PF_INT | PF_IR},
    [P_LOW] = {20.0f, 500.0f, 20.0f, PF_SMOOTH},
    [P_HIGH] = {2000.0f, 18000.0f, 18000.0f, PF_SMOOTH},
    [P_LEVEL] = {-24.0f, 12.0f, 0.0f, PF_SMOOTH},
    [P_MIX] = {0.0f, 100.0f, 100.0f, PF_SMOOTH},
    [P_LENGTH] = {3.0f, 40.0f, 40.0f, 0u},
};

/* A closed box with one 12 inch speaker: resonance, cone break-up, roll-off. */
static const filt_spec voice_spec[VOICES] = {
    {FILT_HIGHPASS, 80.0f, 1.1f, 0.0f}, {FILT_BELL, 115.0f, 1.1f, 4.0f},
    {FILT_BELL, 420.0f, 0.7f, -4.0f},   {FILT_BELL, 2600.0f, 1.1f, 5.0f},
    {FILT_LOWPASS, 4900.0f, 0.9f, 0.0f},
};

/* TRLC-LINKS: REQ-SND-813 */
static void clear_history(void *state)
{
    ircab *s = state;
    accfir_clear(&s->fir);
    filt_clear(&s->low);
    filt_clear(&s->high);
    for (uint32_t i = 0; i < VOICES; i++)
        filt_clear(&s->voice[i]);
}

/* The response in place, or the voice without one, plays from the next block on. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-814 */
static void start(ircab *s)
{
    clear_history(s);
    s->now = PLAY;
}

/* Starts on the response the parameters name; without one the voice plays. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-814 */
static void begin(ircab *s)
{
    uint32_t words = 0, wanted = (uint32_t)(s->v[P_LENGTH] * (DSP_FS_F * 0.001f));
    const float *h = mod_resource((uint32_t)s->v[P_IR], RES_IR, &words);
    s->reload = 0;
    s->taps = h ? words : 0u;
    if (s->taps > wanted)
        s->taps = wanted;
    if (s->taps > TAPS)
        s->taps = TAPS;
    s->at = 0;
    s->fade = s->taps ? 8.0f / (float)s->taps : 0.0f;
    s->energy = s->under[0] = s->under[1] = 0.0f;
    s->now = READ;
    if (!s->taps)
        start(s);
}

/* Tap i of a response, 0 past its end; the last eighth fades, so that a cut is not heard. */
/* TRLC-LINKS: REQ-SND-813 */
static float tap(const ircab *s, const float *h, uint32_t i)
{
    float left = (float)(s->taps - i) * s->fade, x;
    if (i >= s->taps)
        return 0.0f;
    x = h[i];
    if (!(fabsf(x) < 1.0e6f)) /* also a NaN */
        return 0.0f;
    return left < 1.0f ? x * left : x;
}

/* Reads one slice; after the last one the response plays. */
/* TRLC-LINKS: REQ-SND-813 */
static void read_slice(ircab *s)
{
    uint32_t words = 0, end = s->at + SLICE < TAPS ? s->at + SLICE : TAPS;
    const float *h = mod_resource((uint32_t)s->v[P_IR], RES_IR, &words);
    if (!h || words < s->taps) { /* taken away meanwhile */
        s->reload = 1;
        return;
    }
    for (uint32_t i = s->at; i < end; i++) {
        float x = tap(s, h, i);
        accfir_set(&s->fir, i, x);
        s->under[0] += TO_300HZ * (x - s->under[0]);
        s->under[1] += TO_100HZ * (s->under[0] - s->under[1]);
        x = s->under[0] - s->under[1];
        s->energy += x * x;
    }
    s->at = end;
    if (end == TAPS) {
        s->norm = ENERGY / sqrtf(s->energy + 1.0e-12f);
        start(s);
    }
}

/* Outside the audio path; 1 while there is more to do that does not wait for a block to be played. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-814 */
static int idle(void *state)
{
    ircab *s = state;
    if (s->reload && s->now != PLAY && !s->busy)
        begin(s);
    else if (s->now == READ)
        read_slice(s);
    return s->now == READ;
}

/* The cabinet alone, at its own level. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-814 */
static void speak(ircab *s, const float *x, float *y)
{
    if (s->taps) {
        accfir_run(&s->fir, x, y);
        return;
    }
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        y[i] = x[i];
    for (uint32_t i = 0; i < VOICES; i++)
        filt_run(&s->voice[i], y);
}

/* TRLC-LINKS: REQ-SND-813 */
static void tune(ircab *s)
{
    filt_spec low = {FILT_HIGHPASS, s->v[P_LOW], 0.7071f, 0.0f};
    filt_spec high = {FILT_LOWPASS, s->v[P_HIGH], 0.7071f, 0.0f};
    filt_set(&s->low, &low);
    filt_set(&s->high, &high);
    s->retune = 0;
}

/* TRLC-LINKS: REQ-SND-813 */
static int init(void *state)
{
    ircab *s = state;
    if (!accfir_init(&s->fir))
        return 0;
    for (uint32_t i = 0; i < PARAMS; i++)
        s->v[i] = params[i].def;
    for (uint32_t i = 0; i < VOICES; i++)
        filt_set(&s->voice[i], &voice_spec[i]);
    tune(s);
    s->reload = 1;
    return 1;
}

/* TRLC-LINKS: REQ-SND-813 */
static void param(void *state, uint32_t i, float v)
{
    ircab *s = state;
    if (s->v[i] == v)
        return;
    s->v[i] = v;
    if (i == P_IR || i == P_LENGTH)
        s->reload = 1;
    else
        s->retune = 1;
}

/* TRLC-LINKS: REQ-SND-813, REQ-SND-814 */
static void process(void *state, float *const *in, float *const *out, uint32_t n)
{
    ircab *s = state;
    float y[DSP_BLOCK], mix = 0.01f * s->v[P_MIX], level = from_db(s->v[P_LEVEL]), loud;
    (void)n; /* always DSP_BLOCK */
    if (s->retune)
        tune(s);
    mem_zero(y, DSP_BLOCK);
    if (s->now == PLAY)
        speak(s, in[0], y);
    else if (s->busy)
        s->busy--;
    filt_run(&s->low, y);
    filt_run(&s->high, y);
    loud = s->now == PLAY && !s->reload ? mix * level * (s->taps ? s->norm : from_db(VOICE_DB)) : 0.0f;
    ramp_gain(y, &s->wet, loud);
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        out[0][i] = in[0][i];
    ramp_gain(out[0], &s->dry, (1.0f - mix) * level);
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        out[0][i] += y[i];
    if (s->now == PLAY && s->reload) { /* faded out in this block */
        s->now = WAIT;
        s->busy = SETTLE;
    }
}

const blk_class module_class = {
    .n_in = 1,
    .n_out = 1,
    .n_params = PARAMS,
    .params = params,
    .state_size = (uint32_t)sizeof(ircab),
    .init = init,
    .param = param,
    .process = process,
    .reset = clear_history,
    .idle = idle,
};
