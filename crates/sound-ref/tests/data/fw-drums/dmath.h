/* SPDX-License-Identifier: GPL-3.0-or-later
 * Small float math library for the engine (libsharc-rt has no libm). Same source on the SHARC and
 * on the build host, so the simulator tests compare like with like. Accuracy: about 1e-6
 * relative for exp2/log2/sin on their working ranges, enough for coefficients and waveshaping.
 * Polynomials: truncated Taylor/atanh series (standard results, e.g. Abramowitz & Stegun 4.1.27,
 * 4.3.65); the tanh rational is the [7/6] Pade approximant of tanh's continued fraction.
 */
#ifndef DMATH_H
#define DMATH_H

#include <stdint.h>

#define DM_PI      3.14159265358979f
#define DM_2PI     6.28318530717959f
#define DM_LN2     0.693147180559945f

typedef union { float f; uint32_t u; int32_t i; } dm_bits;

/* The small helpers: inline in the per-sample files (build.sh passes -DDM_INLINE with -O2 for
 * board/hot_files.txt: a call costs ~15 cycles, and a call in a loop body keeps it from
 * becoming a hardware loop), called elsewhere (smaller code in the -Os files); dmath.c
 * defines them (DM_DEFINE). */
#if defined(DM_INLINE) || defined(DM_DEFINE)
#ifdef DM_DEFINE
#define DM_FN
#else
#define DM_FN static inline
#endif
DM_FN int32_t dm_ifloor(float x)
{
    int32_t i = (int32_t)x;
    if ((float)i > x)
        i--;
    return i;
}
DM_FN float dm_floor(float x) { return (float)dm_ifloor(x); }
DM_FN float dm_fabs(float x) { return x < 0.0f ? -x : x; }
DM_FN float dm_min(float a, float b) { return a < b ? a : b; }
DM_FN float dm_max(float a, float b) { return a > b ? a : b; }
DM_FN float dm_clamp(float x, float lo, float hi) { return x < lo ? lo : (x > hi ? hi : x); }
/* 1 for a finite x (0 for NaN and +-Inf: x * 0 is NaN for both, +-0 otherwise) */
DM_FN int dm_finite(float x) { return x * 0.0f == 0.0f; }
#undef DM_FN
#else
int32_t dm_ifloor(float x);
float dm_floor(float x);
float dm_fabs(float x);
float dm_min(float a, float b);
float dm_max(float a, float b);
float dm_clamp(float x, float lo, float hi);
int dm_finite(float x);
#endif
float dm_exp2(float x);
float dm_log2(float x);
float dm_exp(float x);
float dm_pow(float a, float b);
float dm_db2lin(float db);
float dm_lin2db(float x);
float dm_sin(float x);
float dm_cos(float x);
float dm_tan(float x);
float dm_sqrt(float x);
float dm_tanh(float x);
/* Note number (69 = A4) to Hz at A4 = 440 Hz. */
float dm_mtof(float note);
/* One-pole smoothing coefficient for a time constant in ms at the sample rate. */
float dm_tc(float ms, float rate);

/* xorshift32 (Marsaglia 2003): white noise for synths and drums. */
uint32_t dm_rand(uint32_t *state);
/* Uniform in [-1, 1). */
float dm_noise(uint32_t *state);

#endif
