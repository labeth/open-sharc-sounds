/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Runs a sound's Faust C (SOUND_C, struct `snd`) on the PC, as a shared library for sound.py. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#define FAUSTFLOAT float
#define MAX_CONTROLS 64
#define BLOCK 32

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

/* The two functions that Faust expects of its architecture. */
/* TRLC-LINKS: REQ-SND-870 */
static inline int max(int a, int b) { return a > b ? a : b; }
/* TRLC-LINKS: REQ-SND-870 */
static inline int min(int a, int b) { return a < b ? a : b; }

#include SOUND_C

typedef struct {
    const char *label[MAX_CONTROLS];
    float *zone[MAX_CONTROLS];
    float lo[MAX_CONTROLS], hi[MAX_CONTROLS];
    int n;
} controls;

/* TRLC-LINKS: REQ-SND-870 */
static void add(void *ui, const char *label, float *zone)
{
    controls *c = ui;
    if (c->n < MAX_CONTROLS) {
        c->label[c->n] = label;
        c->hi[c->n] = 1.0f;
        c->zone[c->n++] = zone;
    }
}

/* TRLC-LINKS: REQ-SND-870 */
static void add_range(void *ui, const char *label, float *zone, float init, float lo, float hi, float step)
{
    controls *c = ui;
    (void)init;
    (void)step;
    add(ui, label, zone);
    c->lo[c->n - 1] = lo;
    c->hi[c->n - 1] = hi;
}

/* TRLC-LINKS: REQ-SND-870 */
static void add_meter(void *ui, const char *label, float *zone, float lo, float hi)
{
    (void)ui;
    (void)label;
    (void)zone;
    (void)lo;
    (void)hi;
}

/* TRLC-LINKS: REQ-SND-870 */
static void open_box(void *ui, const char *label)
{
    (void)ui;
    (void)label;
}

/* TRLC-LINKS: REQ-SND-870 */
static void close_box(void *ui) { (void)ui; }

/* TRLC-LINKS: REQ-SND-870 */
static void declare(void *ui, float *zone, const char *key, const char *value)
{
    (void)ui;
    (void)zone;
    (void)key;
    (void)value;
}

/* A new instance at 48 kHz, with its controls in *c. TRLC-LINKS: REQ-SND-870 */
snd *sound_new(controls *c)
{
    UIGlue g = { c, open_box, open_box, open_box, close_box, add, add, add_range, add_range, add_range,
                 add_meter, add_meter, 0, declare };
    snd *d = calloc(1, sizeof *d);
    if (d == NULL) return NULL;
    c->n = 0;
    initsnd(d, 48000);
    buildUserInterfacesnd(d, &g);
    return d;
}

/* TRLC-LINKS: REQ-SND-870 */
void sound_free(snd *d) { free(d); }

/* TRLC-LINKS: REQ-SND-870 */
int sound_inputs(snd *d) { return getNumInputssnd(d); }

/* Runs whole blocks; in and out hold the channels one after another.
 * TRLC-LINKS: REQ-SND-870 */
void sound_run(snd *d, const float *in, float *out, int n)
{
    int ni = getNumInputssnd(d);
    int no = getNumOutputssnd(d);
    int at;
    int k;
    float *ip[8];
    float *op[8];
    for (at = 0; at + BLOCK <= n; at += BLOCK) {
        for (k = 0; k < ni; k++) ip[k] = (float *)in + k * n + at;
        for (k = 0; k < no; k++) op[k] = out + k * n + at;
        computesnd(d, BLOCK, ip, op);
    }
}
