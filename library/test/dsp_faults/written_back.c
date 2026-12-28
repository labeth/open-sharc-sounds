/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* declare helix_class "utility";
 * declare author "open-helixlt";
 * declare license "GPL-3.0-or-later"; */
/* A chain of 18 values that every block starts from the same first one: what the chain makes of it in a block is
 * not kept. A compiler that writes it back starts the next block from the last value of this one. */
#include "block.h"

typedef struct {
    float gain;
} state;

static float at[64], jump[64];

/* TRLC-LINKS: REQ-SND-933 */
static int init(void *st)
{
    uint32_t i;
    (void)st;
    for (i = 0; i < 19u; i++)
        at[i] = i == 0u ? 1.0f : 0.001f * (float)i;
    return 1;
}

/* TRLC-LINKS: REQ-SND-933 */
DSP_NOINLINE static void chain(int n)
{
    float p = at[0], a1 = at[1], a2 = at[2], a3 = at[3], a4 = at[4], a5 = at[5], a6 = at[6], a7 = at[7], a8 = at[8],
          a9 = at[9], b1 = at[10], b2 = at[11], b3 = at[12], b4 = at[13], b5 = at[14], b6 = at[15], b7 = at[16],
          b8 = at[17], b9 = at[18];
    int i;
    for (i = 0; i < n; i++) {
        float x = p * 0.5f + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9 + b1 + b2 + b3 + b4 + b5 + b6 + b7 + b8 + b9;
        if (x > 0.1f)
            jump[i] = x - p;
        p = x;
    }
}

/* TRLC-LINKS: REQ-SND-933 */
static void param(void *st, uint32_t i, float v)
{
    if (i == 0u)
        ((state *)st)->gain = v;
}

/* TRLC-LINKS: REQ-SND-933 */
static void process(void *st, float *const *in, float *const *out, uint32_t n)
{
    uint32_t i;
    chain((int)n);
    for (i = 0; i < n; i++)
        out[0][i] = in[0][i] * ((state *)st)->gain + jump[i];
}

static const blk_param params[] = {{0.0f, 2.0f, 1.0f, PF_SMOOTH}};
const blk_class module_class = {0u, 1u, 1u, 1u, params, sizeof(state), init, param, process, 0, 0, 0};
