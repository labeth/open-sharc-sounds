/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* The services of the unit's engine that a C module calls, for a computer: memory from the heap, the FIR kernel,
 * and a FIR accelerator that is as late as the one of the unit. For a program that runs one module; node.h
 * calls acc_block() at the end of each block. */
#ifndef SERVICES_H
#define SERVICES_H

#include <math.h>
#include <stdint.h>
#include <stdlib.h>

#include "block.h" /* of crates/soundpack/abi */

/* TRLC-LINKS: REQ-SND-813 */
void *mem_alloc(uint32_t sz, uint32_t region)
{
    (void)region;
    return calloc(1, sz);
}

/* TRLC-LINKS: REQ-SND-813 */
void mem_zero(void *p, uint32_t words)
{
    float *w = p;
    for (uint32_t i = 0; i < words; i++) w[i] = 0.0f;
}

/* What an event carries for 0..1. TRLC-LINKS: REQ-SND-875 */
float hf01(uint32_t u)
{
    float x = u2f(u);
    return x >= 1.0f ? (isfinite(x) ? 1.0f : 0.0f) : (x > 0.0f ? x : 0.0f);
}

/* Words from the first on, so `to` may lie before `from` in the same memory. */
/* TRLC-LINKS: REQ-SND-813 */
static void copy_words(float *to, const float *from, uint32_t words)
{
    for (uint32_t i = 0; i < words; i++) to[i] = from[i];
}

/* Cleared before a module is set up, it leaves the module without the accelerator. */
static uint32_t has_accelerator = 1u;
/* TRLC-LINKS: REQ-SND-813 */
uint32_t acc_available(void) { return has_accelerator; }
/* The channels a module has set up, and which of them run in this block and in the next. */
enum { JOBS = 8 };
typedef struct {
    const acc_ch *ch;
    const float *coef, *in;
    float *out;
    uint32_t taps, in_len, ii;
} job;
static job ready[JOBS], added[JOBS], running[JOBS];
static uint32_t n_ready, n_added, n_running, acc_full; /* acc_full: other sounds have taken all */

/* TRLC-LINKS: REQ-SND-813 */
void acc_ch_set(acc_ch *c, const float *coef, uint32_t taps, const float *in, uint32_t in_len,
                uint32_t ii, float *out)
{
    uint32_t k = 0;
    while (k < n_ready && ready[k].ch != c) k++;
    if (k == JOBS) abort();
    if (k == n_ready) n_ready++;
    ready[k] = (job){.ch = c, .coef = coef, .in = in, .taps = taps, .in_len = in_len, .ii = ii};
    ready[k].out = out;
}
/* TRLC-LINKS: REQ-SND-813 */
uint32_t acc_add(acc_ch *c)
{
    for (uint32_t k = 0; k < n_ready; k++)
        if (ready[k].ch == c && n_added < JOBS && !acc_full) {
            added[n_added++] = ready[k];
            return 1;
        }
    return 0;
}
/* TRLC-LINKS: REQ-SND-813 */
static void acc_run(const job *j, float *out)
{
    for (uint32_t t = 0; t < DSP_BLOCK; t++) {
        const uint32_t at = (j->ii + t) % j->in_len, end = j->in_len - at < j->taps ? j->in_len - at : j->taps;
        float acc = 0;
        for (uint32_t k = 0; k < end; k++) acc += j->coef[k] * j->in[at + k];
        for (uint32_t k = end; k < j->taps; k++) acc += j->coef[k] * j->in[at + k - j->in_len];
        out[t] = acc;
    }
}
/* So many of the next runs are not finished when they have to be. The engine stops such a run and starts the
 * next one or, with acc_goes_on, leaves out what was handed over and stops it only when it is late again. */
static uint32_t acc_slow, acc_goes_on, acc_there = 1u;
/* TRLC-LINKS: REQ-SND-813, REQ-SND-140 */
uint32_t acc_ready(void) { return acc_there; }
static float done[JOBS][DSP_BLOCK]; /* what the running ones write */

/* The runs in progress come to their end, or half of the way: half of the outputs are there, the others are sums
 * that are not complete. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-140 */
static void acc_write(uint32_t all)
{
    for (uint32_t k = 0; k < n_running; k++)
        for (uint32_t t = 0; t < DSP_BLOCK; t++)
            running[k].out[t] = all || t < DSP_BLOCK / 2u ? done[k][t] : 0.5f * done[k][t];
}

/* What was handed over starts to run. */
/* TRLC-LINKS: REQ-SND-813 */
static void acc_start(void)
{
    n_running = n_added;
    for (uint32_t k = 0; k < n_running; k++) {
        running[k] = added[k];
        acc_run(&running[k], done[k]);
        for (uint32_t t = 0; t < DSP_BLOCK; t++) running[k].out[t] = NAN;
    }
}

/* At the end of a block: what was handed over in the block before arrives only now, whatever a module has
 * written to its memory meanwhile, and what was handed over in this one is not to be read before the next has
 * ended. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-140 */
static void acc_block(void)
{
    static uint32_t late;
    const uint32_t slow = acc_slow > 0u;
    acc_slow -= slow;
    acc_write(!slow);
    acc_there = !slow && !late; /* what was handed over beside a run that goes on is left out */
    late = slow && acc_goes_on && !late;
    if (!late) acc_start();
    n_added = 0;
}

/* Nothing is handed over any more: for a new node. */
/* TRLC-LINKS: REQ-SND-813 */
static void acc_forget(void)
{
    n_ready = n_added = n_running = 0;
}

/* y[t] = sum of h[k] x[t - k], as the engine's kernel defines it. */
/* TRLC-LINKS: REQ-SND-813 */
void fir_f_run(fir_f *f, const float *x, float *y)
{
    float *b = f->hist + FIR_PAD;
    copy_words(b + f->taps - 1, x, f->n);
    for (uint32_t t = 0; t < f->n; t++) {
        float acc = 0;
        for (uint32_t k = 0; k < f->taps; k++) acc += f->h[k] * b[f->taps - 1 + t - k];
        y[t] = acc;
    }
    copy_words(b, b + f->n, f->taps - 1);
}

#endif
