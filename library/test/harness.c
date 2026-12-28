/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* Test harness of library/test/check.py. DSP_C is Faust's C output with class name `snd`
 * (faust -lang c -single -cn snd). It runs one sound over test signals under a list of settings
 * and prints one JSON object. Blocks are 32 samples, as on the unit.
 *
 *   harness check SETTINGS KIND       KIND: fx | long (effects with long tails) | inst
 *   harness character SETTINGS     what character.h measures
 *   harness bands SETTINGS         only the response of it
 *   harness played SETTINGS       a phrase, as heard.h measures it
 *   harness heard SETTINGS IN.wav   the same of the output for a file
 *   harness folds SETTINGS        aliasing of high notes (heard.h)
 *   harness meters SETTINGS IN.wav   the meters after the input
 *   harness render SETTINGS ROW IN.wav|- OUT.wav
 *   harness play SETTINGS IN.wav OUT.wav     the name of a setting is the sample at which it
 *                                            takes effect, in ascending order; the first is 0
 *
 * SETTINGS: one line per setting: name, then one value per control in Faust's UI order. The first
 * line is not a setting: it holds 1 for each control that triggers a sound (buttons, drum keys). */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <xmmintrin.h>

#define FAUSTFLOAT float
typedef struct {
    void *uiInterface;
    void (*openTabBox)(void *, const char *);
    void (*openHorizontalBox)(void *, const char *);
    void (*openVerticalBox)(void *, const char *);
    void (*closeBox)(void *);
    void (*addButton)(void *, const char *, float *);
    void (*addCheckButton)(void *, const char *, float *);
    void (*addVerticalSlider)(void *, const char *, float *, float, float, float, float);
    void (*addHorizontalSlider)(void *, const char *, float *, float, float, float, float);
    void (*addNumEntry)(void *, const char *, float *, float, float, float, float);
    void (*addHorizontalBargraph)(void *, const char *, float *, float, float);
    void (*addVerticalBargraph)(void *, const char *, float *, float, float);
    void (*addSoundfile)(void *, const char *, const char *, void **);
    void (*declare)(void *, float *, const char *, const char *);
} UIGlue;
typedef struct {
    void *metaInterface;
    void (*declare)(void *, const char *, const char *);
} MetaGlue;
/* TRLC-LINKS: REQ-SND-801 */
static inline int max(int a, int b) { return a < b ? b : a; }
/* TRLC-LINKS: REQ-SND-801 */
static inline int min(int a, int b) { return a < b ? a : b; }
#include DSP_C
#include "signals.h"

#define MAXP 96
#define MAXCH 4

typedef struct {
    char label[64];
    float *zone;
    int button; /* triggers a sound */
} Ctl;
static Ctl ctl[MAXP];
static int nctl;
#define MAXB 4
static float *bar[MAXB]; /* the meters */
static int nbar;
static snd *d;
static int nin, nout;

/* TRLC-LINKS: REQ-SND-801 */
static void add(const char *l, float *z, int button) {
    if (nctl < MAXP) {
        snprintf(ctl[nctl].label, sizeof ctl[0].label, "%s", l);
        ctl[nctl].zone = z;
        ctl[nctl++].button = button;
    }
}
/* TRLC-LINKS: REQ-SND-801 */
static void ui_open(void *u, const char *l) { (void)u; (void)l; }
/* TRLC-LINKS: REQ-SND-801 */
static void ui_close(void *u) { (void)u; }
/* TRLC-LINKS: REQ-SND-801 */
static void ui_button(void *u, const char *l, float *z) { (void)u; add(l, z, 1); }
/* TRLC-LINKS: REQ-SND-801 */
static void ui_check(void *u, const char *l, float *z) { (void)u; add(l, z, 0); }
/* TRLC-LINKS: REQ-SND-801 */
static void ui_slider(void *u, const char *l, float *z, float i, float a, float b, float s) {
    (void)u; (void)i; (void)a; (void)b; (void)s;
    add(l, z, 0);
}
/* TRLC-LINKS: REQ-SND-801 */
static void ui_bar(void *u, const char *l, float *z, float a, float b) {
    (void)u; (void)l; (void)a; (void)b;
    if (nbar < MAXB) bar[nbar++] = z;
}
/* TRLC-LINKS: REQ-SND-801 */
static void ui_decl(void *u, float *z, const char *k, const char *v) {
    (void)u; (void)z; (void)k; (void)v;
}

/* ---- settings ---- */
#define MAXS 256
static char sname[MAXS][64];
static float sval[MAXS][MAXP];
static int nset;
/* TRLC-LINKS: REQ-SND-801 */
static void read_settings(const char *path) {
    FILE *f = fopen(path, "r");
    float t = 0;
    if (!f || fscanf(f, "%63s", sname[0]) != 1) exit(3);
    for (int i = 0; i < nctl; i++) {
        if (fscanf(f, "%f", &t) != 1) exit(4);
        ctl[i].button = t != 0;
    }
    while (nset < MAXS && fscanf(f, "%63s", sname[nset]) == 1) {
        for (int i = 0; i < nctl; i++)
            if (fscanf(f, "%f", &sval[nset][i]) != 1) exit(4);
        nset++;
    }
    fclose(f);
}
/* TRLC-LINKS: REQ-SND-817 */
static void apply(int s) {
    for (int i = 0; i < nctl; i++) *ctl[i].zone = sval[s][i];
}
/* TRLC-LINKS: REQ-SND-801 */
static void reset(int s) {
    instanceInitsnd(d, 48000); /* clears tables as well, which instanceClear leaves alone */
    apply(s);
}

static float *in[MAXCH], *out[MAXCH];
static int cap;
/* TRLC-LINKS: REQ-SND-801 */
static void run_from(int start, int n) { /* multiples of B, from in[] to out[] */
    float *i[MAXCH], *o[MAXCH];
    for (int k = start; k < start + n; k += B) {
        for (int c = 0; c < MAXCH; c++) {
            i[c] = in[c] + k;
            o[c] = out[c] + k;
        }
        computesnd(d, B, i, o);
    }
}
/* TRLC-LINKS: REQ-SND-801 */
static void run_blocks(int n) { run_from(0, n); }
/* TRLC-LINKS: REQ-SND-817 */
static void fill(const float *x, int n) {
    for (int c = 0; c < MAXCH; c++) memcpy(in[c], x, sizeof(float) * (size_t)n);
}
typedef struct {
    double peak, rms, dc;
    int bad, sub;
} Meas;
/* TRLC-LINKS: REQ-SND-801 */
static Meas measure(int a, int b) {
    Meas m = {0, 0, 0, 0, 0};
    for (int c = 0; c < nout; c++) {
        double s = 0, e = 0;
        for (int i = a; i < b; i++) {
            double v = out[c][i];
            if (!isfinite(v)) {
                m.bad++;
                continue;
            }
            if (fpclassify(out[c][i]) == FP_SUBNORMAL) m.sub++;
            s += v;
            e += v * v;
            if (fabs(v) > m.peak) m.peak = fabs(v);
        }
        s /= (b - a);
        e = sqrt(e / (b - a));
        if (fabs(s) > fabs(m.dc)) m.dc = s;
        if (e > m.rms) m.rms = e;
    }
    return m;
}
/* TRLC-LINKS: REQ-SND-801 */
static double db(double x) { return 20 * log10(x + 1e-10); }
/* TRLC-LINKS: REQ-SND-801 */
static void pm(const char *k, Meas m) {
    printf(",\"%s\":{\"peak\":%.2f,\"rms\":%.2f,\"dc\":%.6f,\"bad\":%d,\"sub\":%d}", k, db(m.peak),
           db(m.rms), m.dc, m.bad, m.sub);
}

#include "spectrum.h"
#include "effects.h"
#include "notes.h"
#include "character.h"
#include "heard.h"

/* ---- WAV, 32-bit float ---- */
/* TRLC-LINKS: REQ-SND-821 */
static void wav_write(const char *path, int n) {
    FILE *f = fopen(path, "wb");
    if (!f) exit(5);
    uint32_t ch = (uint32_t)nout, bytes = (uint32_t)n * ch * 4;
    uint32_t h[11] = {0x46464952, 36 + bytes, 0x45564157, 0x20746d66, 16, 3 | ch << 16, FS,
                      FS * ch * 4, ch * 4 | 32u << 16, 0x61746164, bytes};
    fwrite(h, 4, 11, f);
    for (int i = 0; i < n; i++)
        for (int c = 0; c < nout; c++) fwrite(&out[c][i], 4, 1, f);
    fclose(f);
}
/* Silent buffers for n samples of every channel. */
/* TRLC-LINKS: REQ-SND-801 */
static void room(int n) {
    cap = n;
    for (int c = 0; c < MAXCH; c++) {
        free(in[c]);
        free(out[c]);
        in[c] = calloc((size_t)cap, sizeof(float));
        out[c] = calloc((size_t)cap, sizeof(float));
        if (!in[c] || !out[c]) exit(9);
    }
}
/* TRLC-LINKS: REQ-SND-821 */
static int wav_read(const char *path) { /* only files this harness wrote */
    FILE *f = fopen(path, "rb");
    uint32_t h[11];
    if (!f || fread(h, 4, 11, f) != 11 || (h[5] & 0xffff) != 3 || h[6] != FS) exit(6);
    int ch = (int)(h[5] >> 16), n = (int)h[10] / 4 / ch;
    if (n > cap) room(n);
    for (int i = 0; i < n; i++) {
        float v = 0;
        for (int c = 0; c < ch; c++) {
            if (fread(&v, 4, 1, f) != 1) exit(6);
            in[c][i] = v;
        }
        for (int c = ch; c < MAXCH; c++) in[c][i] = v;
    }
    fclose(f);
    return n / B * B;
}
/* Eight notes, or the drums in turn, a second each. */
/* TRLC-LINKS: REQ-SND-821 */
static void melody(void) {
    static const float notes[8] = {110, 220, 261.63f, 329.63f, 440, 392, 329.63f, 220};
    float *gate = find("gate"), *freq = find("freq"), *gain = find("gain");
    for (int e = 0, drum = -1; e < 8; e++) {
        float *key = gate;
        for (int tries = 0; !key && tries < nctl; tries++) {
            drum = (drum + 1) % nctl;
            if (ctl[drum].button) key = ctl[drum].zone;
        }
        if (freq) *freq = notes[e];
        if (gain) *gain = 0.8f;
        if (key) *key = 1;
        run_from(e * FS, FS * 3 / 4);
        if (key) *key = 0;
        run_from(e * FS + FS * 3 / 4, FS / 4);
    }
}
/* TRLC-LINKS: REQ-SND-821 */
static void render(int s, const char *ip, const char *op) {
    static float x[8 * FS];
    int n = 8 * FS;
    reset(s);
    if (nin == 0) {
        melody();
    } else if (strcmp(ip, "-")) {
        n = wav_read(ip);
        run_blocks(n);
    } else {
        phrase(x, n);
        fill(x, n);
        run_blocks(n);
    }
    wav_write(op, n);
}
/* Controls that move while the sound runs.
 * TRLC-LINKS: REQ-SND-817 */
static void play(const char *ip, const char *op) {
    int n = wav_read(ip), next = 0;
    instanceInitsnd(d, 48000);
    for (int k = 0; k < n; k += B) {
        while (next < nset && atoi(sname[next]) <= k) apply(next++);
        run_from(k, B);
    }
    wav_write(op, n);
}

/* What every meter shows after the input has run under the first setting. */
/* TRLC-LINKS: REQ-SND-825 */
static void meters(const char *ip) {
    int n = wav_read(ip);
    reset(0);
    run_blocks(n);
    printf("[");
    for (int i = 0; i < nbar; i++) printf("%s%.3f", i ? "," : "", *bar[i]);
    printf("]\n");
}

/* TRLC-LINKS: REQ-SND-801 */
int main(int argc, char **argv) {
    if (argc < 3) return 2;
    _mm_setcsr(_mm_getcsr() | 0x8040); /* FTZ and DAZ, as the SHARC */
    d = calloc(1, sizeof(snd));
    initsnd(d, FS);
    nin = getNumInputssnd(d);
    nout = getNumOutputssnd(d);
    if (nin > MAXCH || nout > MAXCH || nout < 1) return 7;
    UIGlue ui = {0, ui_open, ui_open, ui_open, ui_close, ui_button, ui_check, ui_slider, ui_slider,
                 ui_slider, ui_bar, ui_bar, 0, ui_decl};
    buildUserInterfacesnd(d, &ui);
    read_settings(argv[2]);
    room(14 * FS);
    if (argc == 6 && !strcmp(argv[1], "render")) {
        render(atoi(argv[3]), argv[4], argv[5]);
        return 0;
    }
    if (argc == 4 && !strcmp(argv[1], "meters")) {
        meters(argv[3]);
        return 0;
    }
    if (argc == 5 && !strcmp(argv[1], "play")) {
        play(argv[3], argv[4]);
        return 0;
    }
    printf("[");
    if (!strcmp(argv[1], "character")) characters(1);
    else if (!strcmp(argv[1], "bands")) characters(0);
    else if (!strcmp(argv[1], "curves")) curves();
    else if (!strcmp(argv[1], "played")) played();
    else if (!strcmp(argv[1], "folds")) folds();
    else if (argc < 4) return 2;
    else if (!strcmp(argv[1], "heard")) heard(wav_read(argv[3]));
    else if (!strcmp(argv[3], "inst")) check_inst();
    else check_fx(!strcmp(argv[3], "long") ? &lingering : &usual);
    printf("]\n");
    return 0;
}
