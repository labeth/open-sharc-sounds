/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* The arithmetic of fx_rig.py that is too slow in Python, as a shared library: a power spectrum
 * and the slope of a phase. */
#include <stdlib.h>

#include "fft.h"

/* power[0..size/2]: the energy of the n samples x at size/2 + 1 frequencies under a Hann window,
 * scaled so that the sum over a line is its mean square. size is a power of two, n <= size.
 * TRLC-LINKS: REQ-SND-836, REQ-SND-840 */
void power(const float *x, int n, int size, double *out) {
    double *re = calloc((size_t)size, sizeof *re), *im = calloc((size_t)size, sizeof *im);
    if (re && im) {
        for (int i = 0; i < n; i++) re[i] = x[i] * (1 - cos(2 * M_PI * (i + 0.5) / n));
        fft(re, im, size);
        for (int k = 0; k <= size / 2; k++)
            out[k] = (re[k] * re[k] + im[k] * im[k]) * 2 / (1.5 * n * (double)size);
    }
    free(re);
    free(im);
}

/* The frequency of a tone near f in x, in cycles per sample, once every `hop` samples: the turn of its
 * phase between two windows of `win` samples, `hop` apart. Returns how many were written to out.
 * TRLC-LINKS: REQ-SND-838 */
int glide(const float *x, int n, double f, int win, int hop, double *out) {
    double last = 0;
    int found = 0;
    for (int at = 0; at + win <= n; at += hop) {
        double re = 0, im = 0;
        for (int i = 0; i < win; i++) {
            double v = x[at + i] * (1 - cos(2 * M_PI * (i + 0.5) / win)), w = 2 * M_PI * f * (at + i);
            re += v * cos(w);
            im -= v * sin(w);
        }
        double phase = atan2(im, re);
        if (at) out[found++] = f + remainder(phase - last, 2 * M_PI) / (2 * M_PI * hop);
        last = phase;
    }
    return found;
}

/* Adds a plucked string to x from sample `at` on: harmonics of f that are weak where the pick stands and
 * die sooner the higher they are, and the short noise of the pick. All its lines are multiples of f.
 * TRLC-LINKS: REQ-SND-836 */
void pluck(float *x, int n, int at, double f, double level) {
    static const double pick = 0.13, sustain = 0.9; /* place on the string; seconds to 1/e */
    unsigned noise = (unsigned)(f * 1000);
    for (int k = 1; k * f < 9000; k++) {
        double a = level * sin(M_PI * k * pick) / pow(k, 1.2), w = 2 * M_PI * k * f / 48000;
        double fall = exp(-(1 + 0.12 * k) / (sustain * 48000)), e = 1;
        for (int i = at; i < n; i++, e *= fall) x[i] += (float)(a * e * sin(w * (i - at) + 0.3 * k));
    }
    for (int i = at; i < n && i < at + 960; i++) {
        noise = noise * 1664525u + 1013904223u;
        x[i] += (float)(0.15 * level * exp(-(i - at) / 190.0) * ((int)noise / 2147483648.0));
    }
}
