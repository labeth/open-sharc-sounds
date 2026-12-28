/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Low-pass and high-pass of 12 dB per octave whose frequency may move while they sound: a state-variable
 * filter in trapezoidal form (A. Simper, "Linear trapezoidal state variable filter", 2013). Its state is that
 * of a circuit, so new coefficients do not make it jump, as they do in the direct forms of filter.h. */
#ifndef SVF_H
#define SVF_H

#include <math.h>

#include "block.h"

#define SVF_DAMPING 1.4142f /* no peak */

typedef enum { SVF_LOW, SVF_HIGH } svf_kind;
typedef struct { float a1, a2, a3, s1, s2; } svf;

/* TRLC-LINKS: REQ-SND-831 */
static void svf_set(svf *f, float hz)
{
    float g = tanf(3.1415927f / DSP_FS_F * hz);
    f->a1 = 1.0f / (1.0f + g * (g + SVF_DAMPING));
    f->a2 = g * f->a1;
    f->a3 = g * f->a2;
}

/* TRLC-LINKS: REQ-SND-831 */
static void svf_clear(svf *f)
{
    f->s1 = f->s2 = 0.0f;
}

/* One block in place. */
/* TRLC-LINKS: REQ-SND-831 */
static void svf_run(svf *f, svf_kind kind, float *x)
{
    const float a1 = f->a1, a2 = f->a2, a3 = f->a3;
    float s1 = f->s1, s2 = f->s2;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        float in = x[i], d = in - s2, band = a1 * s1 + a2 * d, low = s2 + a2 * s1 + a3 * d;
        s1 = 2.0f * band - s1;
        s2 = 2.0f * low - s2;
        x[i] = kind == SVF_LOW ? low : in - SVF_DAMPING * band - low;
    }
    f->s1 = s1;
    f->s2 = s2;
}

#endif
