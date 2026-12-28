/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Second-order filters for C sound modules with the curves of R. Bristow-Johnson, "Audio EQ cookbook" (1998,
 * W3C note 2021), as state-variable filters in trapezoidal form (A. Simper, "Linear trapezoidal state variable
 * filter", 2013). In the direct form a pole near 20 Hz hangs on the last bit of a coefficient close to 2: one bit
 * moved the sound of a cabinet by -35 dB, so the unit and the PC did not agree. Here each coefficient is about as
 * exact as the frequency itself. */
#ifndef FILTER_H
#define FILTER_H

#include "block.h"
#include "gain.h"
#include <math.h>

typedef enum { FILT_LOWPASS, FILT_HIGHPASS, FILT_BELL, FILT_LOWSHELF, FILT_HIGHSHELF } filt_kind;

/* What a filter does: frequency in Hz, quality, gain in dB (bells and shelves). */
typedef struct {
    filt_kind kind;
    float hz, q, db;
} filt_spec;

typedef struct {
    float g, h, a;    /* the integrators; what of the band goes back; the loop solved for the high-pass */
    float m0, m1, m2; /* shares of the input, the band and the low-pass in the output */
    float s1, s2;     /* state */
} filt;

/* TRLC-LINKS: REQ-SND-820 */
static inline void filt_mix(filt *f, float m0, float m1, float m2)
{
    f->m0 = m0;
    f->m1 = m1;
    f->m2 = m2;
}

/* Sets the coefficients and keeps the state: a sounding filter may be moved. */
/* TRLC-LINKS: REQ-SND-820 */
static inline void filt_set(filt *f, const filt_spec *s)
{
    float g = tanf(3.1415927f / DSP_FS_F * s->hz), k = 1.0f / s->q, amp = powf(10.0f, s->db * 0.025f);
    float up = amp * amp - 1.0f; /* what a gain adds */
    switch (s->kind) {
    case FILT_LOWPASS:
        filt_mix(f, 0.0f, 0.0f, 1.0f);
        break;
    case FILT_HIGHPASS:
        filt_mix(f, 1.0f, -k, -1.0f);
        break;
    case FILT_BELL:
        k /= amp;
        filt_mix(f, 1.0f, k * up, 0.0f);
        break;
    case FILT_LOWSHELF:
        g /= sqrtf(amp);
        filt_mix(f, 1.0f, k * (amp - 1.0f), up);
        break;
    default:
        g *= sqrtf(amp);
        filt_mix(f, amp * amp, k * (1.0f - amp) * amp, -up);
        break;
    }
    f->g = g;
    f->h = g + k;
    f->a = 1.0f / (1.0f + g * f->h);
}

/* TRLC-LINKS: REQ-SND-820 */
static inline void filt_clear(filt *f)
{
    f->s1 = f->s2 = 0.0f;
}

/* One block in place. */
/* TRLC-LINKS: REQ-SND-820 */
static inline void filt_run(filt *f, float *x)
{
    float s1 = f->s1, s2 = f->s2;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        float in = x[i], v1 = f->g * f->a * (in - f->h * s1 - s2), band = s1 + v1, v2 = f->g * band, low = s2 + v2;
        s1 = band + v1;
        s2 = low + v2;
        x[i] = f->m0 * in + f->m1 * band + f->m2 * low;
    }
    f->s1 = s1;
    f->s2 = s2;
}

#endif
