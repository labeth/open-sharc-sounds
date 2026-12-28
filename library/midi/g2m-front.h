/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
 * Guitar to MIDI: the input filters and the levels. */
#ifndef G2M_FRONT_H
#define G2M_FRONT_H

#include "g2m-state.h"

/* Butterworth sections at 48 kHz: b0 b1 b2 a1 a2 (scipy.signal.butter). */
static const float c_hp60[5] = { 9.944617890e-01f, -1.988923578e+00f, 9.944617890e-01f, -1.988892906e+00f, 9.889542499e-01f };   /* high-pass 60 Hz */
static const float c_hp25[5] = { 9.976886737e-01f, -1.995377347e+00f, 9.976886737e-01f, -1.995372005e+00f, 9.953826896e-01f };   /* high-pass 25 Hz */
static const float c_lpg1[5] = { 3.029098209e-04f, 6.058196418e-04f, 3.029098209e-04f, -1.519047529e+00f, 5.842889689e-01f };   /* 4th order 2.2 kHz */
static const float c_lpg2[5] = { 1.000000000e+00f, 2.000000000e+00f, 1.000000000e+00f, -1.729647590e+00f, 8.039340731e-01f };
static const float c_lpb1[5] = { 1.036861927e-05f, 2.073723854e-05f, 1.036861927e-05f, -1.791587697e+00f, 8.040928440e-01f };   /* 4th order 900 Hz */
static const float c_lpb2[5] = { 1.000000000e+00f, 2.000000000e+00f, 1.000000000e+00f, -1.900646564e+00f, 9.139129337e-01f };
static const float c_hf[5] = { 7.931812840e-01f, -1.586362568e+00f, 7.931812840e-01f, -1.543121131e+00f, 6.296040047e-01f };   /* high-pass 2.5 kHz */

/* TRLC-LINKS: REQ-SND-860 */
DSP_NOINLINE static void biquad_run(biquad *q, const float *in, float *out, uint32_t n)
{
    float b0 = q->b0, b1 = q->b1, b2 = q->b2, a1 = q->a1, a2 = q->a2, z1 = q->z1, z2 = q->z2;
    uint32_t i;
    for (i = 0; i < n; i++) {
        float v = in[i];
        float y = b0 * v + z1;
        z1 = b1 * v - a1 * y + z2;
        z2 = b2 * v - a2 * y;
        out[i] = y;
    }
    q->z1 = z1;
    q->z2 = z2;
}

/* TRLC-LINKS: REQ-SND-860 */
static void biquad_set(biquad *q, const float *c)
{
    q->b0 = c[0];
    q->b1 = c[1];
    q->b2 = c[2];
    q->a1 = c[3];
    q->a2 = c[4];
}

/* TRLC-LINKS: REQ-SND-860 */
static float peak_of(const float *x, uint32_t n)
{
    float p = 0.0f;
    uint32_t i;
    for (i = 0; i < n; i++) {
        float a = absf(x[i]);
        if (a > p) p = a;
    }
    return p;
}

/* TRLC-LINKS: REQ-SND-860 */
static float falling(float env, float v, float keep)
{
    return v > env ? v : env * keep;
}

/* Filters a block into y (the lags' input) and measures its peaks. TRLC-LINKS: REQ-SND-860 */
static void front_filter(front *f, const float *in, float *y, uint32_t n)
{
    float t[DSP_BLOCK];
    biquad_run(&f->treble, in, t, n);
    biquad_run(&f->hp, in, y, n);
    biquad_run(&f->lp1, y, y, n);
    biquad_run(&f->lp2, y, y, n);
    f->pick = peak_of(t, n);
    f->level = peak_of(y, n);
}

/* TRLC-LINKS: REQ-SND-860 */
static void front_levels(front *f, uint32_t tick)
{
    f->pick_env = falling(f->pick_env, f->pick, f->pick_keep);
    f->level_env = falling(f->level_env, f->level, f->level_keep);
    f->fall = falling(f->fall, f->level, f->fall_keep);
    f->loud = falling(f->loud, f->level, 0.99977f);
    f->recent[tick % RECENT] = f->level;
    if ((tick & 1u) == 0u || f->level > f->past[tick / 2u % PAST]) f->past[tick / 2u % PAST] = f->level;
    f->now = peak_of(f->recent, RECENT);
}

/* The quietest level that counts as playing. TRLC-LINKS: REQ-SND-865 */
static float gate_level(const g2m *g)
{
    float s = 1.0f - g->p[P_SENS];
    return 0.02f * s * s + 0.0012f;
}

#endif
