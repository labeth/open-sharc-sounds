/* SPDX-License-Identifier: GPL-3.0-or-later
 * Block kernels of the nonlinear blocks (drive, amp, bass amp). On the SHARC they are
 * asm/amp_kern.s (the compiler does not optimise loops yet: these loops are 10-50x faster in
 * asm); the C versions here are the build-host reference and define the arithmetic.
 *
 * - amp_bq_run: biquad over a block, transposed direct form II (struct biquad of lib/filt.h).
 * - amp_tri_run: y = (P(clamp(g x + b, lo, hi)) - tb) * norm, P the [7/6] Pade approximant of
 *   tanh in monic form, |u| <= 4.97 (where P reaches 1). b != 0 makes it an asymmetric,
 *   triode-like soft clipper (even harmonics); tb = P(b) removes its offset and
 *   norm = 1 / (1 - tb^2) restores unit small-signal gain.
 * - amp_os_up / amp_os_down: 2x interpolation / decimation by a 15-tap halfband FIR in
 *   polyphase form (Blackman-windowed sinc; the window method, e.g. Oppenheim & Schafer,
 *   "Discrete-Time Signal Processing", 7.5): up = (x delayed by 4, 8-tap odd-phase FIR of x),
 *   down = 0.5 x the even sample 4 back + 8-tap FIR of the odd samples from one back. Both
 *   phases are centred on even samples, so down(up(x)) is x delayed by exactly 8 samples.
 *   Histories are linear buffers [pad 2 | 8 old | n new] shifted once per block.
 */
#ifndef AMP_KERN_H
#define AMP_KERN_H

#include <stdint.h>
#include "dsp.h"
#include "filt.h"

void amp_bq_run(biquad *f, const float *x, float *y, uint32_t n);
/* DC blocker y = x - x1 + r y1 as a biquad with exact b0 = 1, b1 = -1: its DC gain is exactly
 * zero (a second-order high-pass at a few Hz is not, in float32: its numerator sum is at the
 * rounding level while the denominator sum is ~1e-6). */
void amp_dc_design(biquad *f, float hz);
void amp_bq_run_c(biquad *f, const float *x, float *y, uint32_t n);

/* Field order is used by asm/amp_kern.s. */
typedef struct amp_tri {
    float g, b, lo, hi, tb, norm;
} amp_tri;
/* Sets the shaper; lo/hi are limits of g x + b (clamped to the approximant's +-4.97). */
void amp_tri_set(amp_tri *t, float g, float b, float lo, float hi);
void amp_tri_run(const amp_tri *t, const float *x, float *y, uint32_t n);
void amp_tri_run_c(const amp_tri *t, const float *x, float *y, uint32_t n);
float amp_pade_tanh(float u);

#define AMP_OS_K    4u                    /* halfband taps 4K - 1 = 15 */
#define AMP_OS_T    (2u * AMP_OS_K)       /* polyphase FIR taps */
#define AMP_OS_H    (2u + AMP_OS_T + DSP_BLOCK)   /* pad + 8 old + new */

/* Field order is used by asm/amp_kern.s. n = DSP_BLOCK (input of up, output of down). */
typedef struct amp_os {
    float *cu, *cd, *hu, *he, *ho;
    uint32_t n;
    float half;
    float mcu[AMP_OS_T + 2u], mcd[AMP_OS_T + 2u];
    float mhu[AMP_OS_H], mhe[AMP_OS_H], mho[AMP_OS_H];
} amp_os;

void amp_os_init(amp_os *o);
void amp_os_reset(amp_os *o);
/* x: n samples -> y: 2n */
void amp_os_up(amp_os *o, const float *x, float *y);
/* x: 2n samples -> y: n */
void amp_os_down(amp_os *o, const float *x, float *y);
void amp_os_up_c(amp_os *o, const float *x, float *y);
void amp_os_down_c(amp_os *o, const float *x, float *y);

#endif
