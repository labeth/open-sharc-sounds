/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* accfir.h while outputs of the accelerator do not come (test_accfir.py): WAY BLOCKS, how many in a row, and why:
 * the run is late and stopped (0), late and goes on (1), or the channel is not taken (2). The output is the
 * convolution before and after the gap, never jumps, and every output that did not come is counted. After a
 * reset nothing of the sound before is heard. */
#include <stdio.h>

#include "../host/services.h"
#include "accfir.h"

enum { BLOCKS = 160, SLOW = 100, SAMPLES = BLOCKS * DSP_BLOCK };
static accfir f;
static float x[SAMPLES], y[SAMPLES];
static double want[SAMPLES];

/* A tail that dies slowly: a gap in it is a jump. */
/* TRLC-LINKS: REQ-SND-140 */
static float tap(uint32_t k)
{
    return 0.02f * expf(-(float)k / 1000.0f) * cosf(0.05f * (float)k);
}

/* TRLC-LINKS: REQ-SND-140 */
static void convolve(void)
{
    for (uint32_t n = 0; n < SAMPLES; n++)
        for (uint32_t k = 0; k < ACCFIR_TAPS && k <= n; k++)
            want[n] += (double)tap(k) * x[n - k];
}

/* TRLC-LINKS: REQ-SND-140 */
static uint32_t wrong(uint32_t first, uint32_t missing)
{
    double peak = 0, step = 0, off = 0;
    uint32_t from = first * DSP_BLOCK, to = from + (missing ? missing + 1u : 0u) * DSP_BLOCK;
    for (uint32_t n = 1; n < SAMPLES; n++) {
        if (isnan(y[n]))
            return 1;
        peak = fmax(peak, fabs(want[n]));
        step = fmax(step, fabs((double)y[n] - y[n - 1]));
        if (n < from || n >= to)
            off = fmax(off, fabs(y[n] - want[n]));
    }
    printf("peak %.3g, largest step %.3g, error outside the gap %.3g, %u late of %u\n", peak, step, off, f.missed,
           missing);
    return step > 0.12 * peak || off > 1e-3 || f.missed != missing;
}

/* The largest output of five silent blocks after a reset. */
/* TRLC-LINKS: REQ-SND-140 */
static float after_reset(void)
{
    static const float silence[DSP_BLOCK];
    float out[DSP_BLOCK], most = 0.0f;
    accfir_clear(&f);
    for (uint32_t b = 0; b < 5u; b++) {
        accfir_run(&f, silence, out);
        acc_block();
        for (uint32_t i = 0; i < DSP_BLOCK; i++)
            most = fmaxf(most, fabsf(out[i]));
    }
    return most;
}

/* TRLC-LINKS: REQ-SND-140 */
int main(int argc, char **argv)
{
    uint32_t way, blocks, bad;
    float rest;
    if (argc != 3 || !accfir_init(&f))
        return 2;
    way = (uint32_t)atoi(argv[1]);
    blocks = (uint32_t)atoi(argv[2]);
    acc_goes_on = way == 1u;
    for (uint32_t k = 0; k < ACCFIR_TAPS; k++)
        accfir_set(&f, k, tap(k));
    for (uint32_t n = 0; n < SAMPLES; n++)
        x[n] = sinf(0.05f * (float)n);
    convolve();
    for (uint32_t b = 0; b < BLOCKS; b++) {
        acc_full = way == 2u && b >= SLOW && b < SLOW + blocks;
        accfir_run(&f, x + b * DSP_BLOCK, y + b * DSP_BLOCK);
        if (b == SLOW && way < 2u)
            acc_slow = blocks;
        acc_block();
    }
    /* what is handed over in a block is due two later; a run that goes on takes the place of the next */
    bad = wrong(way == 2u ? SLOW + 2u : SLOW + 1u, acc_goes_on ? (blocks + 1u) / 2u * 2u : blocks);
    rest = after_reset();
    printf("after a reset %.3g\n", rest);
    return bad || rest > 0.0f;
}
