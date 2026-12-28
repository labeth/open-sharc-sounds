/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* A C sound module (docs/sound-modules.md section 4) behind Faust's C interface, for harness.c: the node of
 * library/host, the impulse responses below, one neural model that clips, and settings from the environment:
 * NO_ACCELERATOR, and IDLE_EVERY (idle_every in node.h). */
#ifndef CMODULE_H
#define CMODULE_H

#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../host/node.h"

/* The controls of a kit that are no parameters, its drums, come after them on the page: the note of each */
#define MOST_DRUMS 96u
static const uint32_t drum_key[] = { DRUM_KEYS 0u };
#define DRUMS (sizeof drum_key / sizeof drum_key[0] - 1u)
_Static_assert(DRUMS < MOST_DRUMS, "too many drums");

typedef struct {
    float v[BLK_MAX_PARAMS + MOST_DRUMS]; /* the controls of the page: the parameters, then the drums */
    float struck[MOST_DRUMS];             /* the drums in the last block */
    node on;
} snd;

/* TRLC-LINKS: REQ-SND-813 */
float hf(uint32_t u)
{
    float f;
    memcpy(&f, &u, sizeof f);
    return isfinite(f) ? f : 0.0f;
}

/* Notes a module sends go nowhere here. */
/* TRLC-LINKS: REQ-SND-801 */
int mod_emit_event(uint32_t kind, const uint32_t *a, uint32_t n)
{
    (void)kind; (void)a; (void)n;
    return 1;
}

/* The responses by id: 1 a decaying 400 Hz oscillation with one bad tap; 2 the same eight times as strong;
 * 3 single taps, on both sides of every seam of a cabinet and far past the most it plays; 4 the first tap. */
#define IR_TAPS 6000u
static const uint32_t single[] = {0, 31, 32, 63, 64, 95, 96, 500, 1000, 1500, 1800, 1919, 1920, 3000, 5999};
/* TRLC-LINKS: REQ-SND-813 */
static uint32_t response_of(uint32_t id, float *item)
{
    enum { SHORT = 1500, BAD = 700 };
    memset(item, 0, IR_TAPS * sizeof *item);
    if (id == 3) {
        for (uint32_t i = 0; i < sizeof single / sizeof single[0]; i++) item[single[i]] = 0.5f;
        return IR_TAPS;
    }
    if (id == 4) {
        item[0] = 0.5f;
        return SHORT;
    }
    for (uint32_t i = 0; i < SHORT; i++)
        item[i] = (id == 2 ? 8.0f : 1.0f) * expf(-0.02f * (float)i) * cosf(0.05f * (float)i);
    item[BAD] = NAN; /* not a number: a module must read it as 0 */
    return SHORT;
}

/* Response 14: 1046 taps of any height, up to the highest frequencies, so that a seam between the parts of a
 * convolution shows; it ends at that of irverb.c, where a filter of the later part must hear nothing of it. */
#define DENSE_IR   14u
#define DENSE_TAPS 1046u
/* TRLC-LINKS: REQ-SND-833 */
static const float *dense(uint32_t *words)
{
    static float item[DENSE_TAPS];
    uint32_t k = 1u;
    *words = DENSE_TAPS;
    for (uint32_t i = 0; i < DENSE_TAPS; i++) {
        k = k * 69069u + 1u;
        item[i] = (float)(k >> 16) / 32768.0f - 1.0f;
    }
    return item;
}

/* Response 15: nothing but one echo after 0.42 s, which a module that looks at a part of the taps does not see. */
#define ECHO_IR   15u
#define ECHO_TAP  20001u
/* TRLC-LINKS: REQ-SND-833 */
static const float *echo(uint32_t *words)
{
    static float item[ECHO_TAP + 1u];
    *words = ECHO_TAP + 1u;
    item[ECHO_TAP] = 0.5f;
    return item;
}

/* Responses 10 to 13 are 40 ms, 1 s, 3 s and 4 s long: pulses of known height, so that a module's output
 * shows each of them, and one LAST_PULSE taps before the end. */
#define FIRST_LONG   10u
#define LONG_IR_TAPS 192000u
#define LAST_PULSE   600u
/* TRLC-LINKS: REQ-SND-833 */
static const float *pulses(uint32_t id, uint32_t *words)
{
    static const uint32_t lengths[] = {1920u, 48000u, 144000u, LONG_IR_TAPS};
    static const struct { uint32_t at; float height; } pulse[] = {
        {0, 1.0f}, {700, 0.8f}, {3000, -0.7f}, {7000, 0.6f}, {10001, 0.45f}, {15001, -0.5f}, {40000, 0.5f}, {90000, 0.4f},
    };
    static float item[LONG_IR_TAPS];
    static uint32_t shown;
    *words = lengths[(id - FIRST_LONG) % 4u];
    if (shown != id) {
        memset(item, 0, sizeof item);
        for (uint32_t i = 0; i < sizeof pulse / sizeof *pulse; i++)
            if (pulse[i].at < *words)
                item[pulse[i].at] = pulse[i].height;
        item[*words - LAST_PULSE] = 0.4f;
        shown = id;
    }
    return item;
}

/* Response 5: the 32-bit floats of the file that RESPONSE names, up to 4 s, read once. */
#define FILE_IR 5u
/* TRLC-LINKS: REQ-SND-813, REQ-SND-833 */
static const float *from_file(uint32_t *words)
{
    static float item[LONG_IR_TAPS];
    static uint32_t count, done;
    if (!done) {
        FILE *f = fopen(getenv("RESPONSE"), "rb");
        count = f ? (uint32_t)fread(item, sizeof *item, LONG_IR_TAPS, f) : 0u;
        if (f)
            fclose(f);
        done = 1u;
    }
    *words = count;
    return item;
}

/* TRLC-LINKS: REQ-SND-813 */
const float *mod_resource(uint32_t id, uint32_t kind, uint32_t *words)
{
    static float item[IR_TAPS];
    if (!id || kind != RES_IR) {
        *words = 0;
        return 0;
    }
    if (id == FILE_IR)
        return from_file(words);
    if (id == DENSE_IR)
        return dense(words);
    if (id == ECHO_IR)
        return echo(words);
    if (id >= FIRST_LONG)
        return pulses(id, words);
    *words = response_of(id, item);
    return item;
}

/* TRLC-LINKS: REQ-SND-815 */
void *mod_nam_new(void)
{
    static int one;
    return &one;
}
/* Item 1 is a model that clips at MODEL_CLIP; the engine refuses every other item. */
#define MODEL_CLIP 0.25f
static uint32_t model_runs;
/* TRLC-LINKS: REQ-SND-815, REQ-SND-814 */
uint32_t mod_nam_load(void *h, uint32_t id)
{
    (void)h;
    return model_runs = id == 1;
}
/* TRLC-LINKS: REQ-SND-815 */
void mod_nam_run(void *h, const float *x, float *y)
{
    float limit = model_runs ? MODEL_CLIP : INFINITY;
    (void)h;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) y[i] = fmaxf(-limit, fminf(limit, x[i]));
}

/* TRLC-LINKS: REQ-SND-813 */
static int getNumInputssnd(const snd *d) { (void)d; return (int)module_class.n_in; }
/* TRLC-LINKS: REQ-SND-813 */
static int getNumOutputssnd(const snd *d) { (void)d; return (int)module_class.n_out; }

/* A cleared sound is a new node: the class's reset is for tails only. */
/* TRLC-LINKS: REQ-SND-813 */
static void instanceInitsnd(snd *d, int rate)
{
    const char *rare = getenv("IDLE_EVERY");
    (void)rate;
    has_accelerator = !getenv("NO_ACCELERATOR");
    d->on.idle_every = rare ? (uint32_t)atoi(rare) : 1u;
    if (!node_init(&d->on)) exit(8);
    memset(d->struck, 0, sizeof d->struck);
}
/* A drum is struck where its control leaves 0, with that value as the velocity. */
/* TRLC-LINKS: REQ-SND-816 */
static void strike(snd *d)
{
    const float *drum = d->v + module_class.n_params;
    for (uint32_t i = 0; i < DRUMS; i++) {
        if (drum[i] > 0.0f && d->struck[i] == 0.0f) {
            const uint32_t note[] = { drum_key[i], f2u(drum[i]) };
            module_class.event(d->on.state, EV_NOTE_ON, note, 2u);
        }
        d->struck[i] = drum[i];
    }
}
/* TRLC-LINKS: REQ-SND-813 */
static void initsnd(snd *d, int rate)
{
    instanceInitsnd(d, rate);
}
/* TRLC-LINKS: REQ-SND-813 */
static void computesnd(snd *d, int n, float **in, float **out)
{
    (void)n; /* always DSP_BLOCK */
    memcpy(d->on.v, d->v, sizeof d->on.v);
    node_controls(&d->on);
    strike(d); /* with the controls of this block */
    if (!node_play(&d->on, in, out)) {
        fputs("idle() never ends\n", stderr);
        abort();
    }
}

#endif
