/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * A direct convolution of ACCFIR_TAPS taps (define it before) without latency. The first two blocks of
 * taps run on the core. The FIR accelerator does the rest: a block handed over in block k runs during block
 * k + 1 and is added in block k + 2, which is when those taps are due. Without an accelerator (a build
 * host) the core runs all of them.
 *
 * An output that is late, or that the engine did not take on, is not played: its buffer holds old outputs or,
 * above 1024 taps, sums that are not complete, and only the engine can tell (acc_ready). The tail glides to
 * silence in that block and back in the next one that is there. The outputs go round three buffers, as the
 * engine may let a late run go on for one more block: it then writes into none that is read or handed over
 * meanwhile. */
#ifndef ACCFIR_H
#define ACCFIR_H

#include "block.h"

#define ACCFIR_HEAD (2u * DSP_BLOCK)
#define ACCFIR_TAIL (ACCFIR_TAPS - ACCFIR_HEAD)
/* A window, and the block written while it is read; whole blocks, as blocks are written into it. */
#define ACCFIR_LATE 3u /* output buffers */
#define ACCFIR_RING ((ACCFIR_TAIL + 3u * DSP_BLOCK - 1u) / DSP_BLOCK * DSP_BLOCK)

typedef struct {
    fir_f fir;
    float *core;                                      /* the taps the core runs */
    float tail[ACCFIR_TAIL];                          /* the accelerator's, last tap first */
    float ring[ACCFIR_RING], late[ACCFIR_LATE][DSP_BLOCK]; /* input; accelerator outputs in turn */
    acc_ch ch[ACCFIR_LATE];
    uint32_t taken[ACCFIR_LATE];      /* the engine runs it */
    float last;                       /* the last of the tail that was played */
    uint32_t pos, turn, skip, gap;    /* skip: blocks without outputs, after a reset; gap: the last was late */
    uint32_t missed;                  /* outputs that did not come */
    float taps[ACCFIR_HEAD + 2u], past[FIR_PAD + ACCFIR_HEAD + DSP_BLOCK]; /* the core's: a file names its internal
                                                                            * memory by the size of the state */
} accfir;

/* Without the accelerator the core runs all taps, from external memory; 0 when there is none left. */
/* TRLC-LINKS: REQ-SND-833 */
static int accfir_init(accfir *f)
{
    f->core = f->taps;
    f->fir.hist = f->past;
    f->fir.taps = ACCFIR_HEAD;
    if (!acc_available()) {
        f->core = mem_alloc((uint32_t)((ACCFIR_TAPS + 2u) * sizeof(float)), MEM_EXT);
        f->fir.hist = mem_alloc((uint32_t)((FIR_PAD + ACCFIR_TAPS + DSP_BLOCK) * sizeof(float)), MEM_EXT);
        f->fir.taps = ACCFIR_TAPS;
    }
    f->fir.h = f->core;
    f->fir.n = DSP_BLOCK;
    f->skip = 2u;
    return f->core && f->fir.hist;
}

/* TRLC-LINKS: REQ-SND-833 */
static void accfir_set(accfir *f, uint32_t tap, float x)
{
    if (tap < f->fir.taps)
        f->core[tap] = x;
    else
        f->tail[ACCFIR_TAPS - 1u - tap] = x;
}

/* TRLC-LINKS: REQ-SND-833 */
static void accfir_clear(accfir *f)
{
    mem_zero(f->fir.hist, FIR_PAD + f->fir.taps + DSP_BLOCK - 1u);
    mem_zero(f->ring, ACCFIR_RING);
    f->skip = 2u; /* a run in progress still writes */
    f->gap = 0u;
    f->last = 0.0f;
}

/* Adds an output of the accelerator to y. A late one is not read at all, as it may hold numbers that are none: the
 * last sample glides to silence instead, and the next output that is there rises from it. All steps are exact, so
 * the gain between two outputs in time is 1. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-140 */
static void accfir_add(accfir *f, const float *late, float *restrict y)
{
    const uint32_t gap = !acc_ready() || !f->taken[f->turn], next = gap ? 0u : 1u;
    const float *from = gap ? &f->last : late;
    const float slope = gap ? -1.0f / DSP_BLOCK : f->gap ? 1.0f / DSP_BLOCK : 0.0f;
    float gain = slope > 0.0f ? 0.0f : 1.0f;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        gain += slope;
        y[i] += *from * gain;
        from += next;
    }
    f->last = gap ? 0.0f : late[DSP_BLOCK - 1u];
    f->missed += gap;
    f->gap = gap;
}

/* One block from x to y. */
/* TRLC-LINKS: REQ-SND-833 */
static void accfir_run(accfir *f, const float *x, float *y)
{
    uint32_t turn = f->turn, back = ACCFIR_TAIL - 1u;
    float *late = f->late[turn];
    fir_f_run(&f->fir, x, y);
    if (f->fir.taps == ACCFIR_TAPS)
        return;
    f->turn = turn + 1u < ACCFIR_LATE ? turn + 1u : 0u;
    if (f->skip)
        f->skip--;
    else
        accfir_add(f, f->late[f->turn], y); /* of two blocks ago */
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        f->ring[f->pos + i] = x[i];
    acc_ch_set(&f->ch[turn], f->tail, ACCFIR_TAIL, f->ring, ACCFIR_RING,
               f->pos >= back ? f->pos - back : f->pos + ACCFIR_RING - back, late);
    f->taken[turn] = acc_add(&f->ch[turn]);
    f->pos = f->pos + DSP_BLOCK < ACCFIR_RING ? f->pos + DSP_BLOCK : 0u;
}

#endif
