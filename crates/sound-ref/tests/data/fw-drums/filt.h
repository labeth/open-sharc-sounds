/* SPDX-License-Identifier: GPL-3.0-or-later
 * Filter and delay primitives shared by the blocks.
 *
 * - Biquad coefficients: R. Bristow-Johnson, "Cookbook formulae for audio EQ biquad filter
 *   coefficients" (public note); transposed direct form II.
 * - State-variable filter: A. Simper, "Linear trapezoidal integrated SVF" (Cytomic technical
 *   paper, 2013), zero-delay feedback form.
 * - Delay line: power-of-two ring, linear or cubic (Hermite) interpolated reads.
 */
#ifndef FILT_H
#define FILT_H

#include <stdint.h>

typedef struct biquad {
    float b0, b1, b2, a1, a2;
    float z1, z2;
} biquad;

#define BQ_LP     0
#define BQ_HP     1
#define BQ_BP     2   /* constant 0 dB peak gain */
#define BQ_PEAK   3
#define BQ_LSHELF 4
#define BQ_HSHELF 5
#define BQ_NOTCH  6
#define BQ_AP     7

void bq_design(biquad *f, uint32_t kind, float hz, float q, float gain_db, float fs);
void bq_reset(biquad *f);
float bq_tick(biquad *f, float x);
void bq_block(biquad *f, const float *x, float *y, uint32_t n);

typedef struct svf {
    float g, k, a1, a2, a3;
    float ic1, ic2;
} svf;

void svf_design(svf *f, float hz, float q, float fs);
/* One sample; writes lowpass, bandpass, highpass. */
void svf_tick(svf *f, float x, float *lp, float *bp, float *hp);

/* One-pole lowpass y += a (x - y). */
typedef struct onepole { float a, y; } onepole;
void op_lp_design(onepole *f, float hz, float fs);
float op_lp(onepole *f, float x);

/* DC blocker y = x - x1 + r y1. */
typedef struct dcblock { float r, x1, y1; } dcblock;
void dc_init(dcblock *d, float hz, float fs);
float dc_tick(dcblock *d, float x);

typedef struct delayline {
    float *buf;
    uint32_t mask, pos;
} delayline;

/* Allocates a line of at least `samples` (rounded up to a power of two) in `region`. */
int dl_init(delayline *d, uint32_t samples, uint32_t region);
void dl_clear(delayline *d);
static inline void dl_write(delayline *d, float x)
{
    d->buf[d->pos] = x;
    d->pos = (d->pos + 1u) & d->mask;
}
/* Integer delay of k samples behind the last write (k >= 1). */
static inline float dl_read(const delayline *d, uint32_t k)
{
    return d->buf[(d->pos - k) & d->mask];
}
/* Fractional delay (>= 1), linear interpolation. */
float dl_read_lin(const delayline *d, float k);
/* Fractional delay (>= 2), 4-point Hermite interpolation. */
float dl_read_cubic(const delayline *d, float k);

/* Envelope follower: attack/release one-pole on |x|. */
typedef struct envf { float att, rel, y; } envf;
void env_design(envf *e, float att_ms, float rel_ms, float fs);
float env_tick(envf *e, float x);

/* Linear ADSR, times in seconds, with an exponential-like release by a one-pole. */
typedef struct adsr {
    uint32_t stage;    /* 0 idle, 1 attack, 2 decay, 3 sustain, 4 release */
    float v;
    float a_inc, d_coef, s, r_coef;
} adsr;
void adsr_set(adsr *e, float a, float d, float s, float r, float fs);
void adsr_gate(adsr *e, uint32_t on);
float adsr_tick(adsr *e);

#endif
