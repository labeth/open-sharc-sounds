/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* declare helix_class "utility";
 * declare author "open-helixlt";
 * declare license "GPL-3.0-or-later"; */
/* A line that is written at the place of the sample before, if this sample is quiet. A compiler that takes the
 * place for one below 10 reads a word that the store has just changed from a register. */
#include "block.h"

typedef struct {
    float gain;
} state;

static int line[256], heard[DSP_BLOCK];

/* TRLC-LINKS: REQ-SND-933 */
static int init(void *st)
{
    (void)st;
    return 1;
}

/* TRLC-LINKS: REQ-SND-933 */
DSP_NOINLINE static int written(int n)
{
    int before = 0, sum = 0, i;
    for (i = 0; i < n; i++) {
        int now = heard[i] & 255, place = now < 10 ? before : 0;
        line[place] = i + 1;
        sum += line[100];
        before = now;
    }
    return sum;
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
    float sum;
    for (i = 0; i < n; i++)
        heard[i] = i % 4u == 1u ? 100 : i % 4u == 2u ? 5 : (int)(in[0][i] * 4096.0f);
    sum = (float)(written((int)n) & 1023) * 0.0001f;
    for (i = 0; i < n; i++)
        out[0][i] = in[0][i] * ((state *)st)->gain + sum;
}

static const blk_param params[] = {{0.0f, 2.0f, 1.0f, PF_SMOOTH}};
const blk_class module_class = {0u, 1u, 1u, 1u, params, sizeof(state), init, param, process, 0, 0, 0};
