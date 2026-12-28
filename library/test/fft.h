/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* The Fourier transform of the test programs (radix 2, in place, n a power of two). */
#ifndef FFT_H
#define FFT_H

#include <math.h>

/* TRLC-LINKS: REQ-SND-805 */
static void fft(double *re, double *im, int n) {
    for (int i = 1, j = 0; i < n; i++) {
        int b = n >> 1;
        for (; j & b; b >>= 1) j ^= b;
        j ^= b;
        if (i < j) {
            double t = re[i]; re[i] = re[j]; re[j] = t;
            t = im[i]; im[i] = im[j]; im[j] = t;
        }
    }
    for (int l = 2; l <= n; l <<= 1) {
        double a = -2 * M_PI / l, wr = cos(a), wi = sin(a);
        for (int i = 0; i < n; i += l) {
            double cr = 1, ci = 0;
            for (int k = 0; k < l / 2; k++) {
                int u = i + k, v = u + l / 2;
                double xr = re[v] * cr - im[v] * ci, xi = re[v] * ci + im[v] * cr;
                re[v] = re[u] - xr; im[v] = im[u] - xi;
                re[u] += xr; im[u] += xi;
                double t = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = t;
            }
        }
    }
}

#endif
