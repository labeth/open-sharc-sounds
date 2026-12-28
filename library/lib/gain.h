/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Gains for C sound modules. */
#ifndef GAIN_H
#define GAIN_H

#include "block.h"
#include <math.h>

/* The factor of a gain in dB. */
/* TRLC-LINKS: REQ-SND-804 */
static inline float from_db(float db)
{
    return powf(10.0f, 0.05f * db);
}

/* Multiplies a block by a gain that moves from *now to `to`, so that no step is heard. */
/* TRLC-LINKS: REQ-SND-804 */
static inline void ramp_gain(float *x, float *now, float to)
{
    float g = *now, d = (to - g) * (1.0f / DSP_BLOCK);
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        g += d;
        x[i] *= g;
    }
    *now = to;
}

#endif
