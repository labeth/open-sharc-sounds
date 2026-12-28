/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* Measurements in the frequency domain: aliasing and the magnitude response. Part of harness.c, which includes it once. */
#ifndef SPECTRUM_H
#define SPECTRUM_H

#include "fft.h"

/* ---- aliasing: a tone that is periodic in the window; energy off its harmonics ---- */
#define NF 16384
static double tone_level[2]; /* level of the harmonics, dB */
/* dB of what lies under bin `top` and off the multiples of bin k, against all, for the input in in[], whose
 * period is the window. */
/* TRLC-LINKS: REQ-SND-805, REQ-SND-891 */
static double off_grid(int s, int k, int top, int which) {
    static double re[NF], im[NF];
    enum { FIRST = 4, MOST = 24 };
    reset(s);
    /* A level that still moves, as in a swell, would look like components off the harmonics. */
    double before, now = 0;
    int windows = 0;
    do {
        before = now;
        run_blocks(NF);
        now = db(measure(0, NF).rms);
        windows++;
    } while (windows < FIRST || (windows < MOST && fabs(now - before) > 0.01));
    for (int i = 0; i < NF; i++) {
        re[i] = out[0][i];
        im[i] = 0;
    }
    fft(re, im, NF);
    double harm = 0, off = 0;
    for (int i = 7; i < NF / 2; i++) {
        double e = re[i] * re[i] + im[i] * im[i];
        if (i % k == 0) harm += e;
        else if (i < top) off += e;
    }
    tone_level[which] = 10 * log10(harm / ((double)NF * NF / 2) + 1e-20);
    return 10 * log10((off + 1e-20) / (harm + off + 1e-20));
}
/* Under 20 kHz: nobody hears the rest, where the filters of the oversampling pass to their stop band. */
/* TRLC-LINKS: REQ-SND-805 */
static double alias_db(int s, int k, double amp, int which) {
    for (int c = 0; c < MAXCH; c++)
        for (int i = 0; i < NF; i++)
            in[c][i] = (float)(amp * sin(2 * M_PI * (double)((int64_t)i * k % NF) / NF));
    return off_grid(s, k, (int)(20000.0 * NF / FS), which);
}

/* ---- magnitude response at a small level (impulse), third octaves relative to 1 kHz ---- */
/* TRLC-LINKS: REQ-SND-801 */
static void response(int s) {
    static double re[NF], im[NF];
    static const float f[] = {50, 80, 125, 200, 315, 500, 800, 1000, 1600, 2500, 4000, 6300, 10000,
                              16000};
    reset(s);
    for (int c = 0; c < MAXCH; c++) memset(in[c], 0, sizeof(float) * (size_t)cap);
    run_blocks(NF); /* settle: bias, sag */
    for (int i = 0; i < NF; i++) re[i] = -out[0][NF - B + i % B];
    for (int c = 0; c < MAXCH; c++) in[c][0] = 1e-3f;
    run_blocks(NF);
    for (int i = 0; i < NF; i++) {
        re[i] += out[0][i];
        im[i] = 0;
    }
    fft(re, im, NF);
    printf(",\"resp\":[");
    for (unsigned q = 0; q < sizeof f / sizeof f[0]; q++) {
        int a = (int)(f[q] * 0.89f * NF / FS), b = (int)(f[q] * 1.12f * NF / FS) + 1;
        double e = 0;
        for (int i = a; i <= b; i++) e += re[i] * re[i] + im[i] * im[i];
        printf("%s%.1f", q ? "," : "", 10 * log10(e / (b - a + 1) + 1e-20) + 60);
    }
    printf("]");
}

#endif
