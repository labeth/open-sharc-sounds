/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* The measurements of an effect under every setting, as JSON. Part of harness.c, which includes it once. */
#ifndef EFFECTS_H
#define EFFECTS_H

/* An effect that is measured with long tails (delays, reverbs) gets this many seconds. */
typedef struct {
    int run, tail1_end, tail2, tail2_end;
} Span;
static const Span usual = {3 * FS, FS * 3 / 2, FS * 5 / 2, 3 * FS};
static const Span lingering = {14 * FS, 5 * FS, 9 * FS, 13 * FS};

/* TRLC-LINKS: REQ-SND-802 */
static void quiet(int n) {
    for (int c = 0; c < MAXCH; c++) memset(in[c], 0, sizeof(float) * (size_t)n);
}

/* TRLC-LINKS: REQ-SND-801, REQ-SND-802 */
static void check_silence_and_impulse(int s) {
    int n = FS / 2;
    quiet(n);
    reset(s);
    run_blocks(n);
    pm("silence", measure(n / 2, n));
    reset(s);
    for (int c = 0; c < MAXCH; c++) in[c][0] = 1;
    run_blocks(n);
    pm("impulse", measure(0, n));
}

/* 20 Hz to 20 kHz in a second, at half of full scale. */
/* TRLC-LINKS: REQ-SND-801 */
static void check_sweep(int s) {
    double octaves = log(1000.0);
    for (int i = 0; i < FS; i++) {
        double phase = 20.0 / octaves * (exp((double)i / FS * octaves) - 1);
        for (int c = 0; c < MAXCH; c++) in[c][i] = (float)(0.5 * sin(2 * M_PI * phase));
    }
    reset(s);
    run_blocks(FS);
    pm("sweep", measure(0, FS));
}

/* Half a second of noise without an offset, then silence: the level, and what is left of it. */
/* TRLC-LINKS: REQ-SND-801, REQ-SND-803 */
static void check_noise(int s, const Span *t) {
    int n = FS / 2;
    seed = 3;
    quiet(t->run);
    for (int c = 0; c < MAXCH; c++) {
        float mean = 0;
        for (int i = 0; i < n; i++) mean += (in[c][i] = rnd()) / (float)n;
        for (int i = 0; i < n; i++) in[c][i] -= mean;
    }
    reset(s);
    run_blocks(t->run);
    pm("noise", measure(0, n));
    pm("tail1", measure(FS, t->tail1_end));
    pm("tail2", measure(t->tail2, t->tail2_end));
}

/* TRLC-LINKS: REQ-SND-805 */
static void check_tones(int s) {
    printf(",\"alias\":[%.1f", alias_db(s, 427, 0.25, 0));
    printf(",%.1f],\"tone\":[%.1f,%.1f]", alias_db(s, 1433, 0.25, 1), tone_level[0],
           tone_level[1]);
}

/* TRLC-LINKS: REQ-SND-801 */
static void check_fx(const Span *t) {
    static float g[2 * FS];
    chord(g, 2 * FS);
    for (int s = 0; s < nset; s++) {
        printf("%s{\"name\":\"%s\"", s ? ",\n" : "", sname[s]);
        check_silence_and_impulse(s);
        check_sweep(s);
        check_noise(s, t);
        reset(s);
        fill(g, 2 * FS);
        run_blocks(2 * FS);
        pm("guitar", measure(FS / 4, 2 * FS));
        check_tones(s);
        response(s);
        printf("}");
    }
}

#endif
