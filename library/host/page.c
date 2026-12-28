/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-STUDIO */
/* One C sound module as WebAssembly for the studio's page: the node of node.h behind the functions that a program
 * compiled by Faust has (studio/src/audio/instance.ts). The page gives a pointer to the program, which is not
 * used: a program holds one node, and the module is linked to it. A whole-unit module is two programs (helix_part).
 *
 * The memory has a fixed size (the linker's flags): nothing asks for more while the sound plays. */
#include <math.h>

#include "node.h"
#include "wavenet.h"

#ifdef __wasm__
#define PAGE(name) __attribute__((export_name(#name)))
#else
#define PAGE(name) /* the checks of the repository read this file with other compilers */
#endif
#define CHANNELS (2u * BLK_MAX_IO)

/* A pointer to each channel, then the channels: the page takes them as the end of the program's state. */
static _Alignas(16) float io[CHANNELS * (1u + DSP_BLOCK)];
static node one = {.idle_every = 1u};
/* The item of the library that the sound plays, under the id 1; without one it has no words. */
static struct { uint32_t kind, words; float *data; } item;

/* TRLC-LINKS: REQ-SND-708 */
PAGE(channels) float *channels(void) { return io; }
/* Inputs, outputs, controls. */
/* TRLC-LINKS: REQ-SND-708 */
PAGE(count) uint32_t count(uint32_t what)
{
    const uint32_t all[] = {module_class.n_in, module_class.n_out, module_class.n_params};
    return what < 3u ? all[what] : 0u;
}

/* Room for an item, for the page to fill before init; 0 when there is not so much. */
/* TRLC-LINKS: REQ-SND-783 */
PAGE(item_room) float *item_room(uint32_t kind, uint32_t words)
{
    free(item.data);
    item.data = malloc(words * sizeof *item.data);
    item.kind = kind;
    item.words = item.data ? words : 0u;
    return item.data;
}
/* TRLC-LINKS: REQ-SND-783 */
const float *mod_resource(uint32_t id, uint32_t kind, uint32_t *words)
{
    const int there = id == 1u && item.words && item.kind == kind;
    *words = there ? item.words : 0u;
    return there ? item.data : 0;
}

/* The events that the module sent in the last block, as many as the engine takes: a kind and two operands. */
#define MOST_EVENTS 16u
#define OPERANDS 2u
static struct { uint32_t n, word[MOST_EVENTS][1u + OPERANDS]; } sent;
/* TRLC-LINKS: REQ-SND-788 */
PAGE(emitted) uint32_t *emitted(void) { return &sent.n; }
/* TRLC-LINKS: REQ-SND-788 */
int mod_emit_event(uint32_t kind, const uint32_t *a, uint32_t n)
{
    uint32_t *e = sent.word[sent.n];
    if (sent.n >= MOST_EVENTS || n > OPERANDS) return 0;
    e[0] = kind;
    for (uint32_t i = 0; i < OPERANDS; i++) e[1u + i] = i < n ? a[i] : 0u;
    sent.n++;
    return 1;
}

/* 0 when the module gets no memory; then it stays silent. */
/* TRLC-LINKS: REQ-SND-708 */
PAGE(init) int init(void *at, int rate)
{
    (void)at; (void)rate; /* always DSP_FS */
    for (uint32_t i = 0; i < module_class.n_params; i++) one.v[i] = module_class.params[i].def;
    return node_init(&one);
}
/* TRLC-LINKS: REQ-SND-708 */
PAGE(instanceClear) void instanceClear(void *at)
{
    (void)at;
    if (module_class.reset) module_class.reset(one.state);
}
/* TRLC-LINKS: REQ-SND-704 */
PAGE(setParamValue) void setParamValue(void *at, uint32_t i, float v)
{
    (void)at;
    one.v[i] = v;
}
/* TRLC-LINKS: REQ-SND-714 */
PAGE(getParamValue) float getParamValue(void *at, uint32_t i)
{
    (void)at;
    return one.v[i];
}
/* TRLC-LINKS: REQ-SND-709 */
PAGE(event) void event(uint32_t kind, uint32_t a, float x)
{
    union { float f; uint32_t u; } value = {.f = x};
    uint32_t words[2] = {a, value.u};
    if (module_class.event) module_class.event(one.state, kind, words, 2u);
}
/* A module whose set-up never ends makes no numbers, which the page tells. */
/* TRLC-LINKS: REQ-SND-708 */
PAGE(compute) void compute(void *at, uint32_t n, float **in, float **out)
{
    (void)at; (void)n; /* always DSP_BLOCK */
    sent.n = 0;
    node_controls(&one);
    if (node_play(&one, in, out)) return;
    for (uint32_t c = 0; c < module_class.n_out; c++) out[c][0] = NAN;
}
