/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* accfir.h, the shape of the gap that a late output of the accelerator leaves (test_accfir.py): the argument has a
 * digit for each block, 1 where the output is late, and its buffer holds numbers that are none then. The input is
 * constant, so the tail is too: its gain falls to 0 in the first late block, stays there, and rises to 1 in the next
 * block that is there. */
#include <stdio.h>
#include <string.h>

#include "../host/services.h"
#include "accfir.h"

enum { STEADY = 100, AFTER = 3 };
#define HEIGHT (1.0f / 2048.0f) /* of a tap: every sum of them is exact */
static accfir f;

/* The largest error of a block whose tail goes from one gain to another. */
/* TRLC-LINKS: REQ-SND-140 */
static float block(float from, float to)
{
    const float tail = HEIGHT * (float)ACCFIR_TAIL, head = HEIGHT * (float)ACCFIR_HEAD;
    float x[DSP_BLOCK], y[DSP_BLOCK], off = 0.0f;
    if (!acc_ready())
        for (uint32_t i = 0; i < DSP_BLOCK; i++)
            f.late[(f.turn + 1u) % ACCFIR_LATE][i] = NAN;
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        x[i] = 1.0f;
    accfir_run(&f, x, y);
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        const float gain = from + (to - from) * (float)(i + 1u) / (float)DSP_BLOCK;
        const float error = fabsf(y[i] - head - gain * tail);
        off = error <= off ? off : error; /* takes one that is no number */
    }
    return off;
}

/* TRLC-LINKS: REQ-SND-140 */
int main(int argc, char **argv)
{
    const char *late = argc == 2 ? argv[1] : "";
    const size_t blocks = strlen(late);
    uint32_t missing = 0;
    float gain = 1.0f, most = 0.0f;
    if (blocks == 0u || !accfir_init(&f))
        return 2;
    for (uint32_t k = 0; k < ACCFIR_TAPS; k++)
        accfir_set(&f, k, HEIGHT);
    for (uint32_t b = 0; b < STEADY; b++) {
        (void)block(1.0f, 1.0f);
        if (b + 1u == STEADY)
            acc_slow = late[0] == '1';
        acc_block();
    }
    for (size_t b = 0; b < blocks + AFTER; b++) {
        const float to = acc_ready() ? 1.0f : 0.0f, off = block(gain, to);
        if (!(off < 1.0e-6f)) {
            printf("block %zu, gain %.0f to %.0f: error %.3g\n", b, gain, to, off);
            return 1;
        }
        most = fmaxf(most, off);
        missing += b < blocks && late[b] == '1';
        gain = to;
        acc_slow = b + 1u < blocks && late[b + 1u] == '1';
        acc_block();
    }
    printf("largest error %.3g, %u late\n", most, f.missed);
    return f.missed != missing;
}
