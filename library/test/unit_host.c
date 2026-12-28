/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* Plays the C that soundc wrote for a module, built by gcc, as soundc's runner plays the module in the simulated
 * DSP (crates/soundc/src/sim.rs): the same services of the engine, the same calls in the same order.
 *
 *   unit_host SCRIPT IN OUT [FAULT WORD]
 *
 * SCRIPT as for soundc render --play. IN and OUT are 32-bit floats: IN block after block, in it channel after channel,
 * and every module gets the first of the four channels that it takes; OUT in the same order with the module's channels.
 * FAULT breaks the word WORD of the module's state, or one behind it of a line in external memory, as a wrong compiler
 * would: change, lose or late. WORD -1 prints the words that move from block to block instead. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <xmmintrin.h>

#include "block.h"
/* The runner's services, but for those that hand out addresses: there they are 32 bits wide. */
#define mem_alloc_raw    bench_alloc_raw
#define mem_alloc        bench_alloc
#define mem_alloc_hot    bench_alloc_hot
#define mem_region_words bench_region_words
#define mod_resource     bench_resource
#include "bench_rt.c"
#undef mem_alloc_raw
#undef mem_alloc
#undef mem_alloc_hot
#undef mem_region_words
#undef mod_resource

#define CHANNELS 4
#define TEMPO    120000u /* milli-bpm, as the runner's */
#define EVERY    100     /* blocks from one change of a word to the next */
#define CHANGE   1.01f

extern const blk_class module_class;

/* ---- memory: the state and then the lines, one behind the other, so that a word has one number ---- */
#define WORDS (4u << 20)
static _Alignas(16) uint32_t memory[WORDS], before[WORDS], next;

/* TRLC-LINKS: REQ-SND-933 */
void *mem_alloc_raw(uint32_t sz, uint32_t region)
{
    uint32_t at = next, words = (sz + 15u) / 16u * 4u;
    (void)region;
    if (words > WORDS - next)
        return 0;
    next += words;
    return memory + at;
}

/* TRLC-LINKS: REQ-SND-933 */
void *mem_alloc(uint32_t sz, uint32_t region) { return mem_alloc_raw(sz, region); } /* never used before: zero */

/* TRLC-LINKS: REQ-SND-933 */
void *mem_alloc_hot(uint32_t sz, float **slot) { return *slot = mem_alloc(sz, MEM_EXT); }

/* TRLC-LINKS: REQ-SND-933 */
uint32_t mem_region_words(uint32_t region)
{
    (void)region;
    return WORDS - next;
}

/* No item is loaded in the runner. */
/* TRLC-LINKS: REQ-SND-933 */
const float *mod_resource(uint32_t id, uint32_t kind, uint32_t *words)
{
    (void)id, (void)kind;
    *words = 0;
    return 0;
}

/* ---- the calls of the runner ---- */
/* TRLC-LINKS: REQ-SND-933 */
static void settle(void *st)
{
    for (int k = 0; module_class.idle && module_class.idle(st); k++)
        if (k == 100000) exit(8);
}

/* TRLC-LINKS: REQ-SND-933 */
static void *begin(void)
{
    void *st = mem_alloc(module_class.state_size, MEM_INT);
    rt_tick(TEMPO);
    if (!st || !module_class.init(st)) exit(7);
    for (uint32_t k = 0; k < module_class.n_params && module_class.param; k++)
        module_class.param(st, k, module_class.params[k].def);
    settle(st);
    return st;
}

#define OPERANDS 6
typedef struct {
    int block;
    char what[8]; /* set, event or reset */
    float value;
    uint32_t index, n, words[OPERANDS]; /* index of the control, or kind of the event */
} line;

/* The next line of the script; at the end one that never comes. */
/* TRLC-LINKS: REQ-SND-933 */
static line read_line(FILE *f)
{
    line l = {.block = INT32_MAX};
    char text[160], *at = text, *end;
    int used = 0;
    if (!fgets(text, sizeof text, f)) return l;
    if (sscanf(text, "%d %7s%n", &l.block, l.what, &used) != 2) exit(4);
    if (!strcmp(l.what, "reset")) return l;
    l.index = (uint32_t)strtoul(at + used, &at, 10);
    if (!strcmp(l.what, "set")) l.value = strtof(at, &at);
    for (; l.n < OPERANDS; at = end) {
        l.words[l.n] = (uint32_t)strtoul(at, &end, 10);
        if (end == at) break;
        l.n++;
    }
    return l;
}

/* TRLC-LINKS: REQ-SND-933 */
static void act(void *st, const line *l)
{
    if (!strcmp(l->what, "set")) {
        if (module_class.param) module_class.param(st, l->index, l->value);
    } else if (!strcmp(l->what, "event")) {
        if (module_class.event) module_class.event(st, l->index, l->words, l->n);
    } else {
        if (module_class.reset) module_class.reset(st);
        settle(st);
    }
}

/* ---- faults ---- */
/* After a block, what it left in the word is changed now and then, is lost, or is that of the block before. */
/* TRLC-LINKS: REQ-SND-933 */
static void breaks(const char *fault, long word, int block)
{
    static uint32_t last;
    uint32_t now = memory[word];
    if (!strcmp(fault, "change") && block % EVERY == EVERY - 1) memory[word] = f2u(u2f(now) * CHANGE);
    if (!strcmp(fault, "lose")) memory[word] = 0;
    if (!strcmp(fault, "late")) memory[word] = last;
    last = now;
}

/* The words that a block leaves with another value than the one before did. */
/* TRLC-LINKS: REQ-SND-933 */
static void tell_moving(int block)
{
    for (uint32_t k = 0; k < next; k++)
        if (block > 1 && memory[k] != before[k] && isnormal(u2f(memory[k]))) printf("%u\n", k);
    memcpy(before, memory, next * sizeof *memory);
}

/* TRLC-LINKS: REQ-SND-933 */
int main(int argc, char **argv)
{
    static float x[CHANNELS][DSP_BLOCK], y[CHANNELS][DSP_BLOCK];
    float *in[CHANNELS], *out[CHANNELS];
    const char *fault = argc == 6 ? argv[4] : 0;
    long word = argc == 6 ? atol(argv[5]) : 0;
    FILE *script = fopen(argv[1], "r"), *from = fopen(argv[2], "rb"), *to = fopen(argv[3], "wb");
    if (!script || !from || !to || word >= (long)WORDS) return 3;
    _mm_setcsr(_mm_getcsr() | 0x8040); /* FTZ and DAZ, as the SHARC */
    for (int c = 0; c < CHANNELS; c++) in[c] = x[c], out[c] = y[c];
    void *st = begin();
    line l = read_line(script);
    for (int block = 0; fread(x, sizeof x, 1, from) == 1; block++) {
        for (; l.block <= block; l = read_line(script)) act(st, &l);
        rt_tick(TEMPO);
        module_class.process(st, in, out, DSP_BLOCK);
        if (module_class.idle) module_class.idle(st);
        fwrite(y, sizeof y[0], module_class.n_out, to);
        if (word < 0) tell_moving(block);
        else if (fault) breaks(fault, word, block);
    }
    return fclose(to) != 0;
}
