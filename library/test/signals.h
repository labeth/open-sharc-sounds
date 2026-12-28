/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* The test signals: plucked strings, a chord and a phrase from a fixed seed. Part of harness.c, which includes it once. */
#ifndef SIGNALS_H
#define SIGNALS_H

#include <math.h>
#include <stdint.h>
#include <string.h>

#define FS 48000 /* samples per second */
#define B 32     /* samples per block */

static uint32_t seed = 1;
/* TRLC-LINKS: REQ-SND-817 */
static float rnd(void) {
    seed = seed * 1664525u + 1013904223u;
    return (float)(int32_t)seed * (1.0f / 2147483648.0f);
}
/* One plucked string added to x (Karplus-Strong with fractional tuning, a soft pick, light body
 * damping). */
/* TRLC-LINKS: REQ-SND-817 */
static void pluck(float *x, int n, int at, float f, float amp, float decay, float pick) {
    float buf[2048];
    float per = FS / f - 0.2f;
    int len = (int)per;
    float fr = per - (float)len, lp = 0, prev = 0, tap = 0;
    float g = powf(0.001f, 1.0f / (f * decay));
    int p = 0;
    for (int i = 0; i <= len; i++) {
        lp += pick * (rnd() - lp);
        buf[i] = lp;
    }
    float mean = 0;
    for (int i = 0; i <= len; i++) mean += buf[i] / (float)(len + 1);
    for (int i = 0; i <= len; i++) buf[i] -= mean;
    for (int i = at; i < n; i++) {
        int q = p + 1 > len ? 0 : p + 1;
        float o = buf[p] * fr + buf[q] * (1 - fr);
        float y = (0.8f * o + 0.2f * prev) * g;
        prev = o;
        tap = buf[(p + len / 5) % (len + 1)];
        x[i] += amp * (o - 0.6f * tap);
        buf[p] = y;
        p = q;
    }
}
/* RMS -24 dBFS; pick attacks rounded off to at most -6 dBFS, as a real string and pickup do. */
/* TRLC-LINKS: REQ-SND-817 */
static void normalise(float *x, int n) {
    double e = 1e-12;
    for (int i = n / 8; i < n; i++) e += x[i] * x[i];
    float g = 0.063f / (float)sqrt(e / (n - n / 8));
    for (int i = 0; i < n; i++) x[i] = 0.5f * tanhf(2 * g * x[i]);
}
/* TRLC-LINKS: REQ-SND-817 */
static void chord(float *x, int n) {
    static const float f[6] = {82.41f, 123.47f, 164.81f, 207.65f, 246.94f, 329.63f};
    seed = 7;
    memset(x, 0, sizeof(float) * (size_t)n);
    for (int i = 0; i < 6; i++) pluck(x, n, 600 * i, f[i], 0.2f, 4.0f, 0.5f);
    normalise(x, n);
}
/* Eight seconds: open chord, muted riff, single notes with a double stop. */
/* TRLC-LINKS: REQ-SND-817 */
static void phrase(float *x, int n) {
    static const float riff[8] = {82.41f, 82.41f, 98.0f, 82.41f, 110.0f, 82.41f, 116.54f, 110.0f};
    static const float lead[6] = {329.63f, 392.0f, 440.0f, 493.88f, 587.33f, 659.26f};
    memset(x, 0, sizeof(float) * (size_t)n);
    chord(x, n < 2 * FS ? n : 2 * FS);
    for (int i = 0; i < 8; i++) {
        int at = 2 * FS + i * FS / 4;
        pluck(x, n < at + FS / 4 ? n : at + FS / 4, at, riff[i], 0.35f, i % 3 ? 0.25f : 1.5f, 0.6f);
        pluck(x, n < at + FS / 4 ? n : at + FS / 4, at, riff[i] * 1.4983f, 0.3f,
              i % 3 ? 0.25f : 1.5f, 0.6f);
    }
    for (int i = 0; i < 6; i++) {
        int at = 4 * FS + i * FS / 2, end = at + (i == 5 ? 2 * FS : FS / 2);
        pluck(x, n < end ? n : end, at, lead[i], 0.4f, 4.0f, 0.7f);
        if (i > 3) pluck(x, n < end ? n : end, at, lead[i] * 0.7492f, 0.35f, 4.0f, 0.6f);
    }
    normalise(x, n);
}

#endif
