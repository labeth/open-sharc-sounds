/* SPDX-License-Identifier: GPL-3.0-or-later
 * Inner loops of the drum and click voices: hand-written SHARC assembly (asm/drm_kern.s) on the
 * DSP, the same floating-point operations in the same order in C (drm_kern.c) on the build
 * host. Each kernel takes one pointer to its argument block, and writes the running state
 * (phase, envelopes, noise state) back into it.
 */
#ifndef DRM_KERN_H
#define DRM_KERN_H

#include <stdint.h>
#include "filt.h"

/* Sine-like oscillator from a triangle phase (cycles, [0, 1)) shaped by t (1.5 - 0.5 t^2),
 * pitch f = inc + ib * penv with penv *= pdec, amplitude amp *= adec per sample:
 * out[i] += s * amp * gain. Phase 0.25 gives 0. */
typedef struct dk_osc_a {
    float *out;
    uint32_t n;
    float ph, inc, ib, penv, pdec, amp, adec, gain;
} dk_osc_a;
void dk_osc(dk_osc_a *a);

/* xorshift32 noise (Marsaglia 2003) scaled to [-1, 1): out[i] += nz * env * gain, env *= dec. */
typedef struct dk_noise_a {
    float *out;
    uint32_t n;
    uint32_t *rng;
    float env, dec, gain;
} dk_noise_a;
void dk_noise(dk_noise_a *a);

/* out[i] += src[i] * env * gain, env *= dec. */
typedef struct dk_env_a {
    const float *src;
    float *out;
    uint32_t n;
    float env, dec, gain;
} dk_env_a;
void dk_envmix(dk_env_a *a);

/* Biquad (transposed direct form II, same operation order as bq_tick) over a block. */
typedef struct dk_bq_a {
    biquad *f;
    const float *x;
    float *y;
    uint32_t n;
} dk_bq_a;
void dk_bq(dk_bq_a *a);

/* Bank of k square waves: for each oscillator in turn, out[i] += (ph < 0.5 ? scale : -scale)
 * after ph += inc (wrapped to [0, 1)). */
typedef struct dk_sq_a {
    float *out;
    uint32_t n;
    float *ph;
    const float *inc;
    uint32_t k;
    float scale;
} dk_sq_a;
void dk_squares(dk_sq_a *a);

/* L[i] += src[i] * gl, R[i] += src[i] * gr. */
typedef struct dk_pan_a {
    const float *src;
    float *L, *R;
    uint32_t n;
    float gl, gr;
} dk_pan_a;
void dk_pan(dk_pan_a *a);

void dk_zero(float *p, uint32_t n);

#endif
