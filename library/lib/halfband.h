/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Half and twice the sampling rate for C sound modules, by a half-band filter. */
#ifndef HALFBAND_H
#define HALFBAND_H

#include "block.h"

#define HALFBAND_TAPS 12u                 /* of the filter, without its middle and its zeros */

/* Half of a half-band low-pass: the taps beside the middle one, under a squared cosine window. */
static const float half_band[HALFBAND_TAPS] = {
    -0.002271f, 0.013308f, -0.037554f, 0.083887f, -0.183773f, 0.626402f,
    0.626402f, -0.183773f, 0.083887f, -0.037554f, 0.013308f, -0.002271f,
};

/* Moves n values within a line. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static void shift(float *to, const float *from, uint32_t n)
{
    for (uint32_t i = 0; i < n; i++)
        to[i] = from[i];
}

/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static void clear(float *x, uint32_t n)
{
    for (uint32_t i = 0; i < n; i++)
        x[i] = 0.0f;
}

/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static float dot(const float *restrict a, const float *restrict b)
{
    float sum = 0.0f;
    for (uint32_t i = 0; i < HALFBAND_TAPS; i++)
        sum += a[i] * b[i];
    return sum;
}

/* n samples x to n/2 samples y; line holds the past of x. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
DSP_NOINLINE static void halve(float *line, const float *x, uint32_t n, float *y)
{
    float even[HALFBAND_TAPS + DSP_BLOCK / 2u];
    shift(line, line + n, 2u * HALFBAND_TAPS);
    shift(line + 2u * HALFBAND_TAPS, x, n);
    for (uint32_t i = 0; i < HALFBAND_TAPS + n / 2u; i++)
        even[i] = line[2u * i + 1u];
    for (uint32_t i = 0; i < n / 2u; i++)
        y[i] = 0.5f * line[HALFBAND_TAPS + 2u * i + 2u] + 0.5f * dot(half_band, even + i + 1u);
}

/* n samples x to 2n samples, added to y. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static void twice(float *line, const float *x, uint32_t n, float *y)
{
    shift(line, line + n, HALFBAND_TAPS);
    shift(line + HALFBAND_TAPS, x, n);
    for (uint32_t i = 0; i < n; i++) {
        y[2u * i] += line[HALFBAND_TAPS / 2u + i];
        y[2u * i + 1u] += dot(half_band, line + i + 1u);
    }
}

#endif
