/* ENGMODEL-OWNER-UNIT: FU-SND-PACK */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Block classes: the unit of the engine's graph, and the interface of a sound module
 * (docs/sound-modules.md): the one copy of this header, used by soundc for every module and by
 * the engine (open-helixlt-firmware dsp/). What a module may call is in imports.txt.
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

#define DSP_FS        48000
#define DSP_FS_F      48000.0f
/* Block size in samples (default 32 = 0.667 ms; 16 = 0.333 ms). Even (kernels process SIMD pairs). */
#ifndef DSP_BLOCK
#define DSP_BLOCK     32
#endif

#define BLK_MAX_IO      4
#define BLK_MAX_PARAMS  40

/* Parameter flags. */
#define PF_SMOOTH   1u   /* ramp between values (otherwise applied at once) */
#define PF_INT      2u   /* integer valued (enumerations, resource ids); never smoothed */
#define PF_TEMPO    4u   /* the engine writes the transport's tempo (bpm), at once */
#define PF_IR       8u   /* with PF_INT: the resource id of an impulse response, 0 none */
#define PF_MODEL    16u  /* with PF_INT: the resource id of a neural model, 0 none */
#define PF_HOLD     32u  /* a switch: while it is on the sound holds its level, such as a freeze */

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
    /* (it only reads its inputs: they can be another sound's, or the silence that all share) */
    void (*process)(void *st, float *const *in, float *const *out, uint32_t n);
    void (*event)(void *st, uint32_t kind, const uint32_t *a, uint32_t n);  /* may be 0 */
    void (*reset)(void *st);       /* clear tails; may be 0 */
    /* Slow set-up outside the audio path (e.g. a filter design in software doubles), called from the
     * main loop between audio blocks, after the queued messages; may be 0. In a playing graph a call
     * comes after a block and may take BLK_IDLE_CYCLES. It need not come after every block. The block keeps
     * its own "pending" flag and outputs a safe signal until done. Returns nonzero while work is left
     * (another call is needed): the engine finishes the set-up of a graph being built before it goes live
     * (docs/dsp-protocol.md §7). The state once no work is left must not depend on how many calls it took. */
    int (*idle)(void *st);
} blk_class;

/* Most cycles of a call of idle ([module] idle_cycles in limits.toml; soundc refuses more). */
#define BLK_IDLE_CYCLES 20000u

/* ---- services the runtime offers to blocks ---- */

#define MEM_INT 0   /* internal memory: only for the engine, a sound's is all in its state (soundc refuses more) */
#define MEM_EXT 1   /* external DDR2: long delay lines, sample data */
#define MEM_LOOP 2  /* external DDR2, the looper's region (falls back to MEM_EXT) */
/* Zeroed memory from the graph arena (freed all at once at GRAPH_BEGIN). size as sizeof. */
void *mem_alloc(uint32_t sz, uint32_t region);
/* Clears words. */
void mem_zero(void *p, uint32_t words);
/* Words left in a region itself (no fallback), and an uncleared allocation there. */
uint32_t mem_region_words(uint32_t region);
void *mem_alloc_raw(uint32_t sz, uint32_t region);
/* A small buffer read every sample (a chorus line, reverb diffusers): zeroed memory from the
 * external region (or internal if there is none), which the engine moves to internal memory
 * when the graph is complete (GRAPH_END) if the internal arena still has room then, after
 * every node's state, so no graph that fits without the move fails. *slot holds the address
 * and is rewritten, the contents copied, when the buffer moves: the block keeps no other
 * pointer into it. */
void *mem_alloc_hot(uint32_t sz, float **slot);
/* The FIR accelerator (engine/acc.c): a channel is a TCB (HWR table 3-19). A block sets it
 * up (acc_ch_set: taps coefficients in reverse order at coef, a circular input buffer of
 * in_len words starting the window's history at in + ii, DSP_BLOCK outputs at out) and adds
 * it in a block (acc_add); the run starts at the start of
 * the next block and its DSP_BLOCK outputs are complete by the block after that. 0 from
 * acc_available on the build host. */
typedef struct acc_ch { uint32_t tcb[13]; } acc_ch;
uint32_t acc_available(void);
void acc_ch_set(acc_ch *c, const float *coef, uint32_t taps, const float *in, uint32_t in_len,
                uint32_t ii, float *out);
/* 1: the channel was taken; 0: it is the ninth of a block, or an address or a length is outside the memory of the
 * graph, and its outputs do not come. */
uint32_t acc_add(acc_ch *c);
/* In a block: 1 if the outputs of what was added two blocks ago are complete, or nothing was added. 0: that run
 * was late or was left out for one that was, and the outputs hold anything, also partial sums; the engine counts
 * it. The same for all sounds of a DSP, as their channels are one run. */
uint32_t acc_ready(void);

/* A library item the host loaded: kind RES_IR or RES_MODEL; 0 if the id is 0, missing or of
 * another kind. */
#define RES_IR      1u
#define RES_MODEL   2u
const float *mod_resource(uint32_t id, uint32_t kind, uint32_t *words);
const uint32_t *res_get(uint32_t id, uint32_t *words);

/* Direct-form FIR over a run-time impulse response, one block per call: y[t] = sum h[k] x[t-k];
 * x and y may be the same. One multiply-accumulate per instruction. Fields in this order. */
#define FIR_PAD 2u
typedef struct fir_f {
    const float *h;      /* taps + 2 words (two past the end are read) */
    float *hist;         /* FIR_PAD + taps - 1 + n words, zeroed; the two in different blocks */
    uint32_t taps;       /* >= 2 */
    uint32_t n;          /* DSP_BLOCK */
} fir_f;
void fir_f_run(fir_f *f, const float *x, float *y);

/* The neural amp, one per DSP: state (from init; 0: no memory, or one exists already); an item to
 * play, from idle: NAM_MORE while its set-up goes on (call again with the same id, muted until
 * then), 1 when it runs, 0 when there is none or it is refused; one block with the model's own
 * gains, the first one faded in (x != y; without a model a copy). */
#define NAM_MORE 2u
void *mod_nam_new(void);
uint32_t mod_nam_load(void *h, uint32_t id);
void mod_nam_run(void *h, const float *x, float *y);

/* Queue a DSP -> host message (docs/dsp-protocol.md). Returns 0 if the queue is full. */
int engine_report(uint32_t id, const uint32_t *payload, uint32_t n);

/* From process() only: an event (EV_ kind, n <= 4 operands, copied) for the blocks of the part
 * this node is routed to: later nodes in this block, earlier ones at the start of the next,
 * never this node; also reported to the host. 0 when the block's queue (16) is full. */
int mod_emit_event(uint32_t kind, const uint32_t *a, uint32_t n);
/* From process() only: this block's meter values (n <= 4); the engine reports their peaks. */
void mod_meters(const float *v, uint32_t n);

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
/* TRLC-LINKS: REQ-SND-617 */
static inline float u2f(uint32_t u) { fu32 x; x.u = u; return x.f; }
/* A float operand from the host (events, transport): NaN and +-Inf read as 0, so they never
 * reach arithmetic that indexes tables or converts to an integer (fv-bounds; engine/proto.c,
 * one out-of-line copy) */
float hf(uint32_t u);
/* The same clamped to [0, 1]: velocity and the normalised controllers (a finite but huge value
 * would drive levels and modulation depths, and through them table indices, out of range) */
float hf01(uint32_t u);
/* TRLC-LINKS: REQ-SND-617 */
static inline uint32_t f2u(float f) { fu32 x; x.f = f; return x.u; }

#endif
