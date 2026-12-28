/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* filter.h over all its kinds, from 20 Hz to 16 kHz. Two numbers in dB for each filter: how far its response is from
 * the formula of the cookbook in double precision, and how much the output changes when one coefficient is a last bit
 * off, as another compiler may give it, in the worst block against the level of the whole. */
#include <complex.h>
#include <stdio.h>
#include <string.h>

#include "filter.h"

enum { BLOCKS = 1500, SAMPLES = BLOCKS * DSP_BLOCK, COEFFICIENTS = 6 };
static float noise[SAMPLES], right[SAMPLES], wrong[SAMPLES];

/* White noise, and the same at every run. */
/* TRLC-LINKS: REQ-SND-820 */
static void make_noise(void)
{
    uint32_t seed = 1;
    for (uint32_t i = 0; i < SAMPLES; i++) {
        seed = seed * 1664525u + 1013904223u;
        noise[i] = (float)(int32_t)seed / 4294967296.0f;
    }
}

/* TRLC-LINKS: REQ-SND-820 */
static void run(filt f, const float *x, float *y)
{
    filt_clear(&f);
    memcpy(y, x, SAMPLES * sizeof *y);
    for (uint32_t k = 0; k < BLOCKS; k++)
        filt_run(&f, y + k * DSP_BLOCK);
}

/* TRLC-LINKS: REQ-SND-820 */
static double db(double power) { return 10.0 * log10(power + 1e-30); }

/* The gain of the cookbook's filter at hz, as |H|. */
/* TRLC-LINKS: REQ-SND-820 */
static double wanted(const filt_spec *s, double hz)
{
    double w = 2.0 * M_PI * s->hz / DSP_FS, cs = cos(w), alpha = sin(w) / (2.0 * s->q), g = pow(10.0, s->db / 40.0);
    double sign = s->kind == FILT_LOWSHELF ? 1.0 : -1.0, up = g + 1.0, dn = sign * (g - 1.0), beta = 2.0 * sqrt(g) * alpha;
    double a[3] = {1.0 + alpha, -2.0 * cs, 1.0 - alpha}, b[3] = {0.5 * (1.0 - cs), 1.0 - cs, 0.5 * (1.0 - cs)};
    double complex z = cexp(-I * 2.0 * M_PI * hz / DSP_FS);
    if (s->kind == FILT_HIGHPASS) {
        b[0] = b[2] = 0.5 * (1.0 + cs), b[1] = -1.0 - cs;
    } else if (s->kind == FILT_BELL) {
        b[0] = 1.0 + alpha * g, b[1] = a[1], b[2] = 1.0 - alpha * g;
        a[0] = 1.0 + alpha / g, a[2] = 1.0 - alpha / g;
    } else if (s->kind != FILT_LOWPASS) {
        b[0] = g * (up - dn * cs + beta), b[1] = 2.0 * g * (dn - up * cs), b[2] = g * (up - dn * cs - beta);
        a[0] = up + dn * cs + beta, a[1] = -2.0 * (dn + up * cs), a[2] = up + dn * cs - beta;
    }
    return cabs((b[0] + z * (b[1] + z * b[2])) / (a[0] + z * (a[1] + z * a[2])));
}

/* The largest distance in dB from the wanted response where that is above -60 dB, from the response to an impulse. */
/* TRLC-LINKS: REQ-SND-820 */
static double off_curve(const filt_spec *s, const filt *f)
{
    static float impulse[SAMPLES] = {1.0f};
    double worst = 0.0;
    run(*f, impulse, right);
    for (double hz = 20.0; hz < 20000.0; hz *= 1.26) {
        double complex sum = 0.0, turn = cexp(-I * 2.0 * M_PI * hz / DSP_FS), z = 1.0;
        double want = wanted(s, hz);
        for (uint32_t i = 0; i < SAMPLES; i++, z *= turn)
            sum += right[i] * z;
        if (want > 1e-3)
            worst = fmax(worst, fabs(20.0 * log10(cabs(sum) / want)));
    }
    return worst;
}

/* TRLC-LINKS: REQ-SND-820 */
static double off_a_bit(const filt *f)
{
    double level = 0.0, worst = 0.0;
    run(*f, noise, right);
    for (uint32_t i = 0; i < SAMPLES; i++)
        level += (double)right[i] * right[i] / BLOCKS;
    for (uint32_t k = 0; k < COEFFICIENTS; k++) {
        filt other = *f;
        float *c = (float *)&other + k;
        *c = nextafterf(*c, 9.0f);
        run(other, noise, wrong);
        for (uint32_t b = 0; b < BLOCKS; b++) {
            double sum = 0.0;
            for (uint32_t i = b * DSP_BLOCK; i < (b + 1) * DSP_BLOCK; i++)
                sum += ((double)wrong[i] - right[i]) * ((double)wrong[i] - right[i]);
            worst = fmax(worst, sum);
        }
    }
    return db(worst / level);
}

/* TRLC-LINKS: REQ-SND-820 */
int main(void)
{
    static const float hz[] = {20.0f, 80.0f, 420.0f, 2600.0f, 16000.0f}, gain[] = {-12.0f, 4.0f};
    make_noise();
    for (int kind = FILT_LOWPASS; kind <= FILT_HIGHSHELF; kind++)
        for (uint32_t k = 0; k < sizeof hz / sizeof hz[0]; k++)
            for (uint32_t i = 0; i < 2; i++) {
                filt_spec s = {(filt_kind)kind, hz[k], i ? 1.1f : 0.7071f, gain[i]};
                filt f;
                filt_set(&f, &s);
                printf("%d %g %g %.4f %.1f\n", kind, (double)s.hz, (double)s.db, off_curve(&s, &f), off_a_bit(&f));
            }
    return 0;
}
