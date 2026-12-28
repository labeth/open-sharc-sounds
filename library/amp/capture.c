/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * SPDX-License-Identifier: GPL-3.0-or-later
 * An amplifier played by a neural model of the user's library; the engine runs the model.
 *
 * declare name "Neural Amp";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Plays your own neural capture of an amplifier or pedal, with input level and tone controls";
 * declare helix_class "amp";
 * declare helix_module "org.openhelix.amp.capture";
 * declare tags "amp,neural,capture,model";
 * declare helix_test "level=-26:-12";
 *
 * Until a model is chosen, or when the engine refuses it, the signal passes at its own level through the
 * tone controls (hence the wider range of the level test: a clean signal is less dense). The tone controls come after the model, which has its own controls frozen in.
 */
#include "block.h"
#include "filter.h"

enum { P_MODEL, P_INPUT, P_BASS, P_MIDDLE, P_TREBLE, P_LEVEL, PARAMS };
enum { BASS, MIDDLE, TREBLE, BANDS };

typedef struct {
    float v[PARAMS];
    void *nam;
    uint32_t reload, retune, playing; /* playing: the engine runs a model */
    float drive, level;  /* gains at the end of the last block */
    float dc_in, dc_out; /* state of the DC blocker */
    filt band[BANDS];
} capture;

static const blk_param params[PARAMS] = {
    [P_MODEL] = {0.0f, 65535.0f, 0.0f, PF_INT | PF_MODEL},
    [P_INPUT] = {-24.0f, 24.0f, 0.0f, PF_SMOOTH},
    [P_BASS] = {-12.0f, 12.0f, 0.0f, PF_SMOOTH},
    [P_MIDDLE] = {-12.0f, 12.0f, 0.0f, PF_SMOOTH},
    [P_TREBLE] = {-12.0f, 12.0f, 0.0f, PF_SMOOTH},
    [P_LEVEL] = {-24.0f, 12.0f, 0.0f, PF_SMOOTH},
};

/* TRLC-LINKS: REQ-SND-815 */
static void tune(capture *s)
{
    filt_spec spec[BANDS] = {
        [BASS] = {FILT_LOWSHELF, 140.0f, 0.7f, s->v[P_BASS]},
        [MIDDLE] = {FILT_BELL, 650.0f, 0.6f, s->v[P_MIDDLE]},
        [TREBLE] = {FILT_HIGHSHELF, 2600.0f, 0.7f, s->v[P_TREBLE]},
    };
    for (uint32_t i = 0; i < BANDS; i++)
        filt_set(&s->band[i], &spec[i]);
    s->retune = 0;
}

/* TRLC-LINKS: REQ-SND-815 */
static int init(void *state)
{
    capture *s = state;
    s->nam = mod_nam_new();
    s->retune = 1;
    return s->nam != 0;
}

/* TRLC-LINKS: REQ-SND-815 */
static void param(void *state, uint32_t i, float v)
{
    capture *s = state;
    s->v[i] = v;
    if (i == P_MODEL)
        s->reload = 1;
    else
        s->retune = 1;
}

/* Preparing a model takes many blocks of work, so it happens outside the audio path. */
/* TRLC-LINKS: REQ-SND-815, REQ-SND-814 */
static int idle(void *state)
{
    capture *s = state;
    if (!s->nam) /* never: init() has refused then */
        return 0;
    if (s->reload) {
        s->playing = mod_nam_load(s->nam, (uint32_t)s->v[P_MODEL]);
        s->reload = s->playing == NAM_MORE;
    }
    return (int)s->reload;
}

/* High-pass at 4 Hz: a model may have an offset. */
/* TRLC-LINKS: REQ-SND-803 */
static void block_dc(capture *s, float *y)
{
    float in = s->dc_in, out = s->dc_out;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        out = y[i] - in + 0.9995f * out;
        in = y[i];
        y[i] = out;
    }
    s->dc_in = in;
    s->dc_out = out;
}

/* TRLC-LINKS: REQ-SND-815 */
static void process(void *state, float *const *in, float *const *out, uint32_t n)
{
    capture *s = state;
    float x[DSP_BLOCK], *y = out[0];
    (void)n; /* always DSP_BLOCK */
    if (!s->nam) { /* never: init() has refused then */
        mem_zero(y, DSP_BLOCK);
        return;
    }
    if (s->retune)
        tune(s);
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        x[i] = in[0][i];
    ramp_gain(x, &s->drive, s->playing ? from_db(s->v[P_INPUT]) : 1.0f);
    mod_nam_run(s->nam, x, y);
    block_dc(s, y);
    for (uint32_t i = 0; i < BANDS; i++)
        filt_run(&s->band[i], y);
    ramp_gain(y, &s->level, from_db(s->v[P_LEVEL]));
}

/* The model keeps its own state; the engine clears it with the graph. */
/* TRLC-LINKS: REQ-SND-815 */
static void reset(void *state)
{
    capture *s = state;
    s->dc_in = s->dc_out = 0.0f;
    for (uint32_t i = 0; i < BANDS; i++)
        filt_clear(&s->band[i]);
}

const blk_class module_class = {
    .n_in = 1,
    .n_out = 1,
    .n_params = PARAMS,
    .params = params,
    .state_size = (uint32_t)sizeof(capture),
    .init = init,
    .param = param,
    .process = process,
    .reset = reset,
    .idle = idle,
};
