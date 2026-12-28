/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* The measurements of an instrument: notes by freq, gain and gate, or every button of a drum sound. Part of harness.c, which includes it once. */
#ifndef NOTES_H
#define NOTES_H

/* ---- instruments: freq/gain/gate, or every button of a drum sound ---- */
/* TRLC-LINKS: REQ-SND-801 */
static float *find(const char *l) {
    for (int i = 0; i < nctl; i++)
        if (!strcmp(ctl[i].label, l)) return ctl[i].zone;
    return 0;
}
/* Fundamental by the first strong maximum of the normalised autocorrelation. */
/* TRLC-LINKS: REQ-SND-816 */
static double pitch(const float *x, int n, double expect) {
    int lo = (int)(FS / expect * 0.7), hi = (int)(FS / expect * 1.4) + 2, best = lo;
    double r[3], bv = -1;
    for (int l = lo; l <= hi; l++) {
        double a = 0, e = 1e-20, f = 1e-20;
        for (int i = 0; i + hi + 1 < n; i++) {
            a += x[i] * x[i + l];
            e += x[i] * x[i];
            f += x[i + l] * x[i + l];
        }
        a /= sqrt(e * f);
        if (a > bv) {
            bv = a;
            best = l;
        }
    }
    for (int q = 0; q < 3; q++) {
        int l = best - 1 + q;
        r[q] = 0;
        for (int i = 0; i + hi + 1 < n; i++) r[q] += x[i] * x[i + l];
    }
    double den = r[0] - 2 * r[1] + r[2];
    double p = best + (den != 0 ? 0.5 * (r[0] - r[2]) / den : 0);
    return 1200 * log2(FS / p / expect);
}
/* Presses `key` 20 times in a second; the highest peak and all bad samples. */
/* TRLC-LINKS: REQ-SND-801 */
static Meas retrigger(float *key) {
    Meas all = {0, 0, 0, 0, 0};
    for (int k = 0; k < 20; k++) {
        *key = (float)(k & 1);
        run_blocks(FS / 20);
        Meas m = measure(0, FS / 20);
        if (m.peak > all.peak) all.peak = m.peak;
        all.bad += m.bad;
    }
    return all;
}

/* One note: held for a second, released for three, then retriggered. hz is 0 for a drum; the
 * tuning is measured when `tuned`. */
/* TRLC-LINKS: REQ-SND-816 */
static void check_note(const char *id, float *key, float hz, int tuned) {
    float *freq = find("freq"), *gain = find("gain");
    if (freq) *freq = hz;
    if (gain) *gain = 0.8f;
    run_blocks(B);
    *key = 1;
    run_blocks(FS);
    printf("{\"id\":\"%s\",\"cents\":%.1f", id,
           freq && tuned ? pitch(out[0] + FS / 4, FS / 4, hz) : 0.0);
    pm("on", measure(0, FS));
    *key = 0;
    run_blocks(3 * FS);
    pm("rel1", measure(0, FS));
    pm("rel2", measure(2 * FS, 3 * FS));
    pm("retrig", retrigger(key));
    printf("}");
}

/* TRLC-LINKS: REQ-SND-802 */
static void start(int s, float *gate) {
    reset(s);
    if (gate) *gate = 0;
}

/* TRLC-LINKS: REQ-SND-816 */
static void check_notes(int s, float *gate) {
    static const float notes[3] = {55, 220, 1760};
    for (int e = 0; e < 3; e++) {
        start(s, gate);
        printf("%s", e ? "," : "");
        check_note("", gate, notes[e], s == 0);
    }
}

/* TRLC-LINKS: REQ-SND-816 */
static void check_drums(int s) {
    const char *comma = "";
    for (int i = 0; i < nctl; i++) {
        if (!ctl[i].button) continue;
        reset(s);
        printf("%s", comma);
        check_note(ctl[i].label, ctl[i].zone, 0, 0);
        comma = ",";
    }
}

/* TRLC-LINKS: REQ-SND-816 */
static void check_inst(void) {
    float *gate = find("gate");
    for (int c = 0; c < MAXCH; c++) memset(in[c], 0, sizeof(float) * (size_t)cap);
    for (int s = 0; s < nset; s++) {
        printf("%s{\"name\":\"%s\"", s ? ",\n" : "", sname[s]);
        start(s, gate);
        run_blocks(FS / 2);
        pm("silence", measure(0, FS / 2));
        printf(",\"notes\":[");
        if (gate) check_notes(s, gate);
        else check_drums(s);
        printf("]}");
    }
}

#endif
