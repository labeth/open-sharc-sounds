/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* What a player hears: the balance and the course of a played phrase, and the folded overtones of high notes.
 * Part of harness.c, which includes it once. */
#ifndef HEARD_H
#define HEARD_H

#define THIRDS 24      /* from 60 Hz to 12 kHz */
#define HEARD (6 * FS) /* of the phrase: chord, riff, notes */
#define COURSE (FS / 100)

/* dB of each third octave of the first n samples against all of them. */
/* TRLC-LINKS: REQ-SND-897 */
static void balance(int n) {
    static double re[NF], im[NF], sum[NF / 2];
    double part[THIRDS], all = 1e-20;
    memset(sum, 0, sizeof sum);
    for (int a = 0; a + NF <= n; a += NF / 2) {
        for (int i = 0; i < NF; i++) {
            re[i] = mono(a + i) * (0.5 - 0.5 * cos(2 * M_PI * i / NF));
            im[i] = 0;
        }
        fft(re, im, NF);
        for (int i = 0; i < NF / 2; i++) sum[i] += re[i] * re[i] + im[i] * im[i];
    }
    for (int q = 0; q < THIRDS; q++) {
        double f = 60 * pow(2, q / 3.0) * NF / FS;
        part[q] = 1e-20;
        for (int i = (int)(f * 0.891) + 1; i <= (int)(f * 1.1225); i++) part[q] += sum[i];
        all += part[q];
    }
    printf(",\"balance\":[");
    for (int q = 0; q < THIRDS; q++) printf("%s%.2f", q ? "," : "", 10 * log10(part[q] / all));
    printf("]");
}

/* dBFS of every 10 ms. */
/* TRLC-LINKS: REQ-SND-897 */
static void course(int n) {
    printf(",\"course\":[");
    for (int a = 0; a + COURSE <= n; a += COURSE) printf("%s%.1f", a ? "," : "", db(measure(a, a + COURSE).rms));
    printf("]");
}

/* TRLC-LINKS: REQ-SND-897 */
static void played(void) {
    static float x[8 * FS];
    phrase(x, 8 * FS);
    for (int s = 0; s < nset; s++) {
        fill(x, HEARD);
        reset(s);
        run_blocks(HEARD);
        printf("%s{\"name\":\"%s\"", s ? ",\n" : "", sname[s]);
        balance(HEARD);
        course(HEARD);
        printf("}");
    }
}

/* The same for n samples that are in in[] already, under the first setting. */
/* TRLC-LINKS: REQ-SND-824 */
static void heard(int n) {
    reset(0);
    run_blocks(n);
    printf("{\"name\":\"%s\"", sname[0]);
    balance(n);
    course(n);
    printf("}");
}

/* What is off the grid of `base` bins and under 12 kHz, in dB of all harmonics, for notes on the multiples `m`
 * of the base with the first four harmonics of a string; -20 dBFS, as a hard played note. */
/* TRLC-LINKS: REQ-SND-891 */
static double folded(int s, int base, const int *m, int notes) {
    static const double string[4] = {1, 0.45, 0.25, 0.12};
    double power = 0;
    for (int h = 0; h < 4; h++) power += notes * string[h] * string[h] / 2;
    for (int i = 0; i < NF; i++) {
        double v = 0;
        for (int k = 0; k < notes; k++)
            for (int h = 0; h < 4; h++)
                v += string[h] * sin(2 * M_PI * (double)((int64_t)i * base * m[k] * (h + 1) % NF) / NF + k + h);
        for (int c = 0; c < MAXCH; c++) in[c][i] = (float)(0.1 * v / sqrt(power));
    }
    return off_grid(s, base, NF / 4, 0);
}

/* The high E at the twelfth fret; and the worst of a fourth, a major and a minor third around C sharp 6. An
 * interval must be exact: what the sound itself makes of two notes then lies on the grid, and only folded
 * tones are off it. */
/* TRLC-LINKS: REQ-SND-891 */
static void folds(void) {
    static const int one[1] = {1}, base[3] = {127, 95, 75}, two[3][2] = {{3, 4}, {4, 5}, {5, 6}};
    for (int s = 0; s < nset; s++) {
        double worst = -200;
        for (int i = 0; i < 3; i++) worst = fmax(worst, folded(s, base[i], two[i], 2));
        printf("%s{\"name\":\"%s\",\"one\":%.1f,\"two\":%.1f}", s ? ",\n" : "", sname[s],
               folded(s, 450, one, 1), worst);
    }
}

#endif
