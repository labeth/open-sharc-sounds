/* SPDX-License-Identifier: GPL-3.0-or-later
 * Block classes: the unit of the graph (docs/dsp-engine.md "Blocks").
 *
 * A block has a fixed number of mono input and output channels, a parameter list with ranges
 * and defaults, and state allocated by the runtime. The runtime smooths parameters (linear
 * ramps at block rate) and calls `param` with the current value whenever it changes; a block
 * computes its coefficients there. `process` runs one block (n = DSP_BLOCK samples) and must
 * not assume in != out pointers are distinct from each other across channels; the runtime gives
 * distinct buffers. Events (notes, controls, transport, commands) reach the blocks of a part.
 */
#ifndef BLOCK_H
#define BLOCK_H

#include <stdint.h>

/* A helper kept out of line in -O2 files (code size; sharc-cc from bdded58, gcc for the host). */
#define DSP_NOINLINE __attribute__((noinline))
#include "dsp.h"

#define BLK_MAX_IO      4
#define BLK_MAX_PARAMS  40

/* Parameter flags. */
#define PF_SMOOTH   1u   /* ramp between values (otherwise applied at once) */
#define PF_INT      2u   /* integer valued (enumerations, resource ids); never smoothed */

typedef struct blk_param {
    float min, max, def;
    uint32_t flags;
} blk_param;

/* Event kinds delivered to `event` (operands as in docs/dsp-protocol.md). */
#define EV_NOTE_ON      1u  /* a[0] note, a[1] velocity (f32 bits, 0..1] */
#define EV_NOTE_OFF     2u  /* a[0] note */
#define EV_BEND         3u  /* a[0] semitones (f32 bits) */
#define EV_CONTROL      4u  /* a[0] control id, a[1] value (f32 bits, 0..1) */
#define EV_ALL_OFF      5u
#define EV_TRANSPORT    6u  /* transport changed (read g_tp) */
#define EV_PATTERN      7u  /* a[0] pattern id, a[1] steps, a[2] voices, a[3..] packed velocities */
#define EV_CHAIN        8u  /* a[0] n, a[1..n] pattern ids */
#define EV_COMMAND      9u  /* a[0] command, a[1..] operands (looper, tuner) */

/* Control ids of EV_CONTROL (MIDI controller numbers where one exists). */
#define CTL_MODWHEEL    1u
#define CTL_EXPRESSION  11u
#define CTL_SUSTAIN     64u
#define CTL_AFTERTOUCH  128u

typedef struct blk_class {
    uint32_t type;                 /* protocol type id (proto/blocks.toml) */
    uint32_t n_in, n_out;
    uint32_t n_params;
    const blk_param *params;
    uint32_t state_size;           /* sizeof the state struct */
    /* Called once after allocation (state zeroed). Returns 0 if it could not get memory. */
    int (*init)(void *st);
    void (*param)(void *st, uint32_t idx, float v);
    void (*process)(void *st, float *const *in, float *const *out, uint32_t n);
    void (*event)(void *st, uint32_t kind, const uint32_t *a, uint32_t n);  /* may be 0 */
    void (*reset)(void *st);       /* clear tails; may be 0 */
    /* Slow set-up outside the audio path (e.g. a filter design in software doubles): called
     * from the main loop between audio blocks, after the queued messages (graph_idle); may
     * be 0. The block keeps its own "pending" flag and outputs a safe signal until done. */
    void (*idle)(void *st);
} blk_class;

/* All classes linked into the image (blocks/registry.c). */
const blk_class *blk_find(uint32_t type);
/* The i-th class (0-based), 0 past the end. */
const blk_class *blk_index(uint32_t i);

/* ---- services the runtime offers to blocks ---- */

#define MEM_INT 0   /* internal memory: state, short delay lines */
#define MEM_EXT 1   /* external DDR2: long delay lines, sample data */
#define MEM_LOOP 2  /* external DDR2, the looper's region (falls back to MEM_EXT) */
/* Zeroed memory from the graph arena (freed all at once at GRAPH_BEGIN). size as sizeof. */
void *mem_alloc(uint32_t sz, uint32_t region);
/* Words left in a region itself (no fallback), and an uncleared allocation there. */
uint32_t mem_region_words(uint32_t region);
void *mem_alloc_raw(uint32_t sz, uint32_t region);

/* A downloaded resource (IR, model weights); 0 if absent. */
const uint32_t *res_get(uint32_t id, uint32_t *words);

/* Queue a DSP -> host message (docs/dsp-protocol.md). Returns 0 if the queue is full. */
int engine_report(uint32_t id, const uint32_t *payload, uint32_t n);

/* Transport (docs/dsp-protocol.md TRANSPORT): 16th-note steps, advanced by the engine. Step
 * boundaries falling inside the current block, with swing applied to odd steps, are listed in
 * trig_off/trig_step before any block runs. */
#define TP_MAX_TRIG 4
typedef struct transport {
    uint32_t playing;
    float bpm;
    float swing;            /* 0 .. 0.5: delay of odd steps as a fraction of a step */
    uint32_t step;          /* integer step at block start */
    float frac;             /* fraction of a step at block start, [0, 1) */
    float inc;              /* steps per sample */
    uint32_t trig_n;
    uint32_t trig_off[TP_MAX_TRIG];
    uint32_t trig_step[TP_MAX_TRIG];
    uint32_t started;       /* 1 in the block where playback started */
    /* Exact position: 1 step = TP_UNITS_PER_STEP units, a sample advances mbpm units
     * (milli-bpm), so tempo changes and long runs never drift. */
    uint32_t rem;           /* units into the current step, < TP_UNITS_PER_STEP */
    uint32_t mbpm;
    /* Phase correction from the host's reference (TP_SYNC): units still to add (or take
     * away), spread over blocks at most 1/64 of a block's advance each; adj this block. */
    int32_t slew, adj;
    /* swing offset (units) of the current step, latched when the step starts: a swing change
     * while it plays applies from the next step (else a step could sound twice or not at all) */
    uint32_t sw_step;
} transport;
#define TP_UNITS_PER_STEP 720000000u   /* 48000 * 60 / 4 * 1000 */
extern transport g_tp;
/* Phase [0, 1) at the start of this block of a cycle `period_steps` 16th steps long, locked
 * to the transport position (periods dividing 48 steps, which all sync divisions do). */
float transport_phase(float period_steps);

typedef union { float f; uint32_t u; int32_t i; } fu32;
static inline float u2f(uint32_t u) { fu32 x; x.u = u; return x.f; }
/* A float operand from the host (events, transport): NaN and +-Inf read as 0, so they never
 * reach arithmetic that indexes tables or converts to an integer (fv-bounds; engine/proto.c,
 * one out-of-line copy) */
float hf(uint32_t u);
/* The same clamped to [0, 1]: velocity and the normalised controllers (a finite but huge value
 * would drive levels and modulation depths, and through them table indices, out of range) */
float hf01(uint32_t u);
/* Pitch bend from the host (semitones), within +-48 */
#define HF_BEND(u) dm_clamp(hf(u), -48.0f, 48.0f)
static inline uint32_t f2u(float f) { fu32 x; x.f = f; return x.u; }

#endif
