/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* accfir.h with ACCFIR_TAPS taps (test_accfir.py gives the number) against the sum that defines a convolution,
 * sample by sample, until its ring has gone round twice. Built with the bounds checks of gcc, which see a write
 * past the end of any array of the struct; the words around it are watched as well. */
#include <stdio.h>

#include "../host/services.h"
#include "accfir.h"

enum { GUARDS = 64, BLOCKS = 2u * ACCFIR_TAPS / DSP_BLOCK + 8u, SAMPLES = BLOCKS * DSP_BLOCK };
#define GUARD 12345.0f
static struct {
    float before[GUARDS];
    accfir f;
    float after[GUARDS];
} box;
static float h[ACCFIR_TAPS], x[SAMPLES], y[SAMPLES];

/* TRLC-LINKS: REQ-SND-075 */
static float noise(void)
{
    static uint32_t seed = 1;
    seed = seed * 1664525u + 1013904223u;
    return (float)(int32_t)seed / 2147483648.0f;
}

/* The largest error of the output. */
/* TRLC-LINKS: REQ-SND-075 */
static double error(void)
{
    double worst = 0;
    for (uint32_t n = 0; n < SAMPLES; n++) {
        double want = 0;
        for (uint32_t k = 0; k < ACCFIR_TAPS && k <= n; k++)
            want += (double)h[k] * x[n - k];
        if (isnan(y[n]))
            return INFINITY;
        worst = fmax(worst, fabs(y[n] - want));
    }
    return worst;
}

/* TRLC-LINKS: REQ-SND-075 */
int main(void)
{
    uint32_t touched = 0;
    for (uint32_t i = 0; i < GUARDS; i++)
        box.before[i] = box.after[i] = GUARD;
    has_accelerator = !getenv("NO_ACCELERATOR");
    if (!accfir_init(&box.f))
        return 1;
    for (uint32_t k = 0; k < ACCFIR_TAPS; k++)
        accfir_set(&box.f, k, h[k] = noise());
    accfir_clear(&box.f);
    for (uint32_t n = 0; n < SAMPLES; n++)
        x[n] = noise();
    for (uint32_t b = 0; b < BLOCKS; b++) {
        accfir_run(&box.f, x + b * DSP_BLOCK, y + b * DSP_BLOCK);
        acc_block();
    }
    for (uint32_t i = 0; i < GUARDS; i++)
        touched += box.before[i] != GUARD || box.after[i] != GUARD;
    printf("error %.3g, %u guard words changed\n", error(), touched);
    return error() > 1e-3 || touched;
}
