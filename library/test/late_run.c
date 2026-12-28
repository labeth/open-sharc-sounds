/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * SPDX-License-Identifier: GPL-3.0-or-later
 * Not a sound: it passes its input and gives the FIR accelerator so much to do that the run of its DSP is
 * late, for test_late_run.py. A channel takes 49 + 4 N + W (N / 4 + 2) PCLK, here 48,113 of the 150,000 of a
 * block: with 3 or more beside a response a run is late, with 6 or more it is so for two blocks.
 *
 * declare name "Late Run";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Test only: keeps the FIR accelerator busy for longer than a block";
 * declare helix_class "utility";
 * declare helix_module "org.openhelix.test.late_run";
 * declare tags "test";
 */
#include "block.h"

#define TAPS     4000u
#define CHANNELS 7u /* the engine takes 8 */

typedef struct {
    uint32_t channels;
    float taps[TAPS], out[DSP_BLOCK]; /* zeros: taps and input */
    acc_ch ch[CHANNELS];
} late_run;

static const blk_param params[1] = {{0.0f, (float)CHANNELS, 0.0f, PF_INT}};

/* TRLC-LINKS: REQ-SND-140 */
static int init(void *state)
{
    late_run *s = state;
    for (uint32_t i = 0; i < CHANNELS; i++)
        acc_ch_set(&s->ch[i], s->taps, TAPS, s->taps, TAPS, 0u, s->out);
    return 1;
}

/* TRLC-LINKS: REQ-SND-140 */
static void param(void *state, uint32_t i, float v)
{
    late_run *s = state;
    (void)i; /* there is one */
    s->channels = (uint32_t)v;
}

/* TRLC-LINKS: REQ-SND-140 */
static void process(void *state, float *const *in, float *const *out, uint32_t n)
{
    late_run *s = state;
    (void)n; /* always DSP_BLOCK */
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        out[0][i] = in[0][i];
    for (uint32_t i = 0; i < CHANNELS; i++)
        if (i < s->channels)
            (void)acc_add(&s->ch[i]);
}

const blk_class module_class = {
    .n_in = 1,
    .n_out = 1,
    .n_params = 1,
    .params = params,
    .state_size = (uint32_t)sizeof(late_run),
    .init = init,
    .param = param,
    .process = process,
};
