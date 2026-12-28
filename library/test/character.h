/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* What a sound sounds like, in numbers: its response, its harmonics, its static curve and its timing under
 * every setting. Part of harness.c, which includes it once. */
#ifndef CHARACTER_H
#define CHARACTER_H

#define BANDS 29 /* third octaves from 25 Hz to 16 kHz */

/* The mean of the output channels: what a mono system plays. */
/* TRLC-LINKS: REQ-SND-822 */
static double mono(int i) {
    double y = 0;
    for (int c = 0; c < nout; c++) y += out[c][i];
    return y / nout;
}

/* dB of the response to a small impulse in each band, of the mono sum; the output at rest is
 * subtracted. */
/* TRLC-LINKS: REQ-SND-822 */
static void bands(int s) {
    static double re[NF], im[NF];
    reset(s);
    quiet(NF);
    run_blocks(NF);
    for (int i = 0; i < NF; i++) re[i] = -mono(NF - B + i % B);
    for (int c = 0; c < MAXCH; c++) in[c][0] = 1e-3f;
    run_blocks(NF);
    for (int i = 0; i < NF; i++) {
        re[i] += mono(i);
        im[i] = 0;
    }
    fft(re, im, NF);
    printf(",\"bands\":[");
    for (int q = 0; q < BANDS; q++) {
        double f = 25 * pow(2, q / 3.0) * NF / FS, e = 0;
        int a = (int)(f * 0.89) + 1, b = max(a, (int)(f * 1.12));
        for (int i = a; i <= b; i++) e += re[i] * re[i] + im[i] * im[i];
        printf("%s%.2f", q ? "," : "", 10 * log10(e / (b - a + 1) + 1e-20) + 60);
    }
    printf("]");
}

/* A sine that starts at sample `from` and lasts n samples, over what in[] holds. */
/* TRLC-LINKS: REQ-SND-822 */
static void tone(int from, int n, double f, double level) {
    double a = pow(10, level / 20);
    for (int c = 0; c < MAXCH; c++)
        for (int i = 0; i < n; i++) in[c][from + i] = (float)(a * sin(2 * M_PI * f * i / FS));
}

/* dB of the component f in n samples of the mono sum from sample a. */
/* TRLC-LINKS: REQ-SND-822 */
static double component(int a, int n, double f) {
    double c = 0, s = 0, w = 2 * M_PI * f / FS;
    for (int i = 0; i < n; i++) {
        c += mono(a + i) * cos(w * i);
        s += mono(a + i) * sin(w * i);
    }
    return db(2 * hypot(c, s) / n);
}

/* Harmonics 1 to 6 of a 200 Hz tone, soft, played and hard: the first in dBFS, the others against it. */
/* TRLC-LINKS: REQ-SND-822 */
static void harmonics(int s) {
    static const double level[3] = {-40, -20, -8};
    printf(",\"harmonics\":[");
    for (int k = 0; k < 3; k++) {
        reset(s);
        tone(0, FS, 200, level[k]);
        run_blocks(FS);
        double first = component(FS / 2, FS / 4, 200);
        printf("%s[%.2f", k ? "," : "", first);
        for (int h = 2; h <= 6; h++)
            printf(",%.2f", component(FS / 2, FS / 4, 200 * h) - first);
        printf("]");
    }
    printf("]");
}

/* Output in dBFS for a 500 Hz tone from `low` to 0 dBFS in steps of `step`. */
/* TRLC-LINKS: REQ-SND-822, REQ-SND-890 */
static void curve(int s, int low, int step) {
    printf(",\"curve\":[");
    for (int k = 0; low + step * k <= 0; k++) {
        reset(s);
        tone(0, FS, 500, low + step * k);
        run_blocks(FS);
        printf("%s%.2f", k ? "," : "", db(measure(FS * 3 / 4, FS).rms));
    }
    printf("]");
}

/* Milliseconds after sample `from` until the gain of a tone stays within a tenth (in dB) of its way
 * to the end; 0 if it moves by less than 1 dB. */
/* TRLC-LINKS: REQ-SND-822 */
static double settling(int from, int n) {
    enum { STEP = 96 }; /* a period of 500 Hz: 2 ms */
    double first = db(measure(from + STEP, from + 2 * STEP).rms);
    double last = db(measure(from + n - STEP, from + n).rms);
    if (fabs(last - first) < 1) return 0;
    for (int a = from + n - STEP; a > from; a -= STEP)
        if (fabs(db(measure(a, a + STEP).rms) - last) > 0.1 * fabs(last - first))
            return (a - from) / 48.0;
    return 0;
}

/* A 500 Hz tone at -30, a second at -8, then two at -30 dBFS: overshoot of the step in dB and the time to
 * settle after the step up and the step down. */
/* TRLC-LINKS: REQ-SND-822 */
static void timing(int s) {
    tone(0, FS, 500, -30);
    tone(FS, FS, 500, -8);
    tone(2 * FS, 2 * FS, 500, -30);
    reset(s);
    run_blocks(4 * FS);
    printf(",\"timing\":[%.2f,%.1f,%.1f]",
           db(measure(FS, FS + 96).rms) - db(measure(2 * FS - 4800, 2 * FS).rms), settling(FS, FS),
           settling(2 * FS, 2 * FS));
}

/* How far the channels differ for the same input, in dB of the sum: -200 when they are equal. */
/* TRLC-LINKS: REQ-SND-822 */
static void width(int s, int n) {
    static float x[2 * FS];
    double side = 0, middle = 0;
    chord(x, n);
    fill(x, n);
    reset(s);
    run_blocks(n);
    for (int i = 0; i < n; i++) {
        side += pow(out[nout - 1][i] - out[0][i], 2);
        middle += pow(out[nout - 1][i] + out[0][i], 2);
    }
    printf(",\"level\":%.2f,\"width\":%.1f", db(measure(FS / 4, n).rms),
           10 * log10((side + 1e-20) / (middle + 1e-20)));
}

/* The static curves alone, finer. */
/* TRLC-LINKS: REQ-SND-890 */
static void curves(void) {
    for (int s = 0; s < nset; s++) {
        printf("%s{\"name\":\"%s\"", s ? ",\n" : "", sname[s]);
        curve(s, -40, 5);
        printf("}");
    }
}

/* TRLC-LINKS: REQ-SND-822 */
static void characters(int all) {
    for (int s = 0; s < nset; s++) {
        printf("%s{\"name\":\"%s\"", s ? ",\n" : "", sname[s]);
        bands(s);
        if (all) {
            width(s, 2 * FS);
            printf(",\"alias\":[%.1f", alias_db(s, 427, 0.25, 0));
            printf(",%.1f]", alias_db(s, 1433, 0.25, 1));
            harmonics(s);
            curve(s, -60, 10);
            timing(s);
        }
        printf("}");
    }
}

#endif
