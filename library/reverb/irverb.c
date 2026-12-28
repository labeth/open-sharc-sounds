/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * SPDX-License-Identifier: GPL-3.0-or-later
 * A room from an impulse response of the user's library, by partitioned convolution.
 *
 * declare name "Your Room";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Plays your own recording of a room, up to 3 s, without latency; a wooden hall until you choose one";
 * declare helix_class "reverb";
 * declare helix_module "org.openhelix.reverb.irverb";
 * declare helix_ir_samples "144000";
 * declare helix_test "code=6500";  (two transforms, partitions and a reader of responses)
 * declare tags "reverb,ir,convolution,room";
 *
 * Methods: W. G. Gardner, "Efficient convolution without input-output delay", J. Audio Eng. Soc. 43(3), 1995;
 * F. Wefers, "Partitioned convolution algorithms for real-time auralization", 2015 (uniform partitions with
 * a ring of input spectra, here in two sizes); D. H. Bailey (below).
 *
 * The first ACCFIR_TAPS taps are convolved directly, at 48 kHz. The rest runs at 24 kHz, in two stages of equal
 * partitions: a stage of partitions of `hop` samples gathers a hop, works on it during the next one and
 * plays it after that, so its first partition is due two hops after the sound. The highs of a room die
 * first, so later partitions keep fewer bins (`bands`): from half a second on those below 6 kHz, from
 * one second on those below 3 kHz. Spectra lie in external memory as pairs of 16-bit numbers.
 *
 * The work of a hop is cut into units, a few for each block, so that all blocks cost about the same. A new
 * response is read and transformed by the same units, with frames of its own. A new graph waits in idle() for
 * the loudness, the direct part and the first EARLY partitions only. The rest is read while the room plays, by
 * process() itself, in what the stages leave of each block (read_beside): always before it is due, because a
 * partition that is not read yet costs no multiplication either. The loudness is guessed from a part of the
 * taps at first, and known when all are read.
 *
 * Length fades the last quarter of what it leaves, tap by tap: the taps are shaped before their transform. When it is
 * turned, each partition gets a gain at once, and those with a slope in them, or with an old one, are read again beside
 * the playing, before what is still to be read of a new response. A partition is read into a spare place and changes places with its
 * forerunner between two hops, so nobody hears half of one.
 */
#define ACCFIR_TAPS 1056u           /* where stage 0 begins, and what doubling and twice halving the rate delay */
#include "accfir.h"
#include "gain.h"
#include "fourier.h"
#include "halfband.h"
#include "svf.h"

#define HALF      (DSP_BLOCK / 2u)  /* samples of a block at 24 kHz */
#define LONGEST   144000u           /* taps: 3 s */
#define BUILT_IN  96000u            /* taps of the built-in hall */
#define SLICE     128u              /* taps read in a unit */
#define HEARD     2u                /* blocks of taps that the head takes in a unit */
#define MEASURED  4u                /* blocks of taps measured in a unit: */
#define CLOSELY   4096u             /* all of the first taps, */
#define SKIP      19u               /* then one block of so many: prime, so that regular echoes are not all hit */
#define EAR       0.0816f           /* of a low-pass at 650 Hz: two weigh the taps as a guitar plays them and an ear hears them */
#define STAGES    2u
#define BANDS     3u
#define LINE      64u               /* values of the longest line of a far transform */
#define EARLY     8u                /* partitions read before the room plays */
#define SPARSE    2592u             /* taps of the hall with gaps, all read before it plays: they cost more */
#define PIECE     64u               /* bins multiplied at a time: each band is a multiple of it wide */
#define RING      8192u             /* samples of input at 24 kHz: 4 hops of the largest stage */
#define BEFORE    16384u            /* room of the pre-delay */
#define HISTORY   (RING + BEFORE)   /* they lie one after the other */
#define FRAME     4096u             /* of the largest stage */
#define DIFFUSERS 4u
#define LINES     (149u + 223u + 331u) /* of the diffusers in internal memory */
#define LOUDNESS  0.18f             /* gain that makes a response as loud as the other reverbs */
#define SLOTS     49u               /* the direct part and all partitions */
#define ROWS      (3u * 14u + 34u + 10u + 4u) /* bands of all partitions */
#define NEAR      (4u * (256u + 2048u) + 2u * ROWS + 2u * (SLOTS - 1u)) /* words of both stages in internal memory */
#define SHARE_MOST 2.0f             /* of a gain that stands in for a slope */
#define UNREAD    (-1.0f)           /* a length that no slope has */
#define SHARE_STEP 0.125f           /* the most that the gain of a partition changes in a hop */
#define DOOR_STEP 0.03125f          /* of the pre-delay, which goes over to a new one in 32 blocks */

enum { P_IR, P_PRE, P_LENGTH, P_SPREAD, P_LOW, P_HIGH, P_MIX, P_LEVEL, PARAMS };
typedef enum { GATHER, FORWARD, SPLIT, PACK, MULTIPLY, JOIN, INVERSE, GIVE, REST } work;
typedef enum { WAIT, MEASURE, READ_HEAD, READ_FIRST, PLAY } phase; /* WAIT: silent, a response is to be read */

/* Bins from..to of the first `parts` partitions, `at` words into the spectra of a stage. */
typedef struct { uint32_t from, to, parts, at; } band;

/* A stage: samples of a partition, samples or bins of a unit, units of a block, pieces of a block, and units
 * of a pass of the transform. */
typedef struct {
    uint32_t hop, unit, units, pieces, passes;
    float turn_re, turn_im, per_hop; /* exp(j pi / hop); 1 / hop */
    band bands[BANDS];
    uint32_t words;                  /* of all spectra of the input */
    uint32_t slot, tap;              /* of its first partition */
} plan;

static const plan plans[STAGES] = {
    {256u, 256u, 3u, 6u, 1u, 0.999924702f, 0.0122715383f, 1.0f / 256.0f, {{0u, 128u, 14u, 0u}, {128u, 192u, 14u, 1792u}, {192u, 256u, 14u, 2688u}}, 3584u, 1u, ACCFIR_TAPS},
    {2048u, 512u, 1u, 6u, 2u, 0.999998823f, 0.0015339802f, 1.0f / 2048.0f, {{0u, 512u, 34u, 0u}, {512u, 1024u, 10u, 17408u}, {1024u, 2048u, 4u, 22528u}}, 26624u, 15u, ACCFIR_TAPS + 14u * 512u},
};

/* Cycles of a block without the stages, of a piece, of the units of a stage in the order of `work`, and of
 * those of the readers: the least figures that no block of a measurement went beyond. The reader goes on in a block as
 * long as ALLOWED is kept, below the 22 % of a DSP that the sound may take. */
#define ALLOWED 65500u
#define A_WAIT  4200u               /* of the core for memory that the accelerator uses at the same time */
#define A_BLOCK (14100u + A_WAIT)
#define A_PIECE 3500u
#define A_CUT   2500u               /* a change of a filter, before the block */
#define A_SHARE 100u                /* of what Length leaves of a partition */
#define A_SEEK  9000u               /* to find what is to be read again */
#define A_LOOK  14500u              /* of the reader before the room plays; the built-in hall is the dearest to read */
static const uint32_t costs[STAGES][REST + 1u] = {
    {2600u, 3700u, 8800u, 8800u, 0u, 11400u, 4200u, 100u, 0u},
    {14100u, 14000u, 21100u, 13000u, 0u, 22000u, 14900u, 1400u, 0u},
};
static const uint32_t reader_costs[MULTIPLY + 1u] = {11200u, 11900u, 11400u, 5000u, 1500u}; /* the last one: to settle */

/* The columns or rows of a transform that a reader does in one unit (far_transform). */
typedef struct { uint32_t high, wide, columns, rows, turn; } errand; /* turn: from root to root in the plan */
static const errand errands[STAGES] = {{16u, 16u, 4u, 4u, 48u}, {64u, 32u, 1u, 2u, 6u}};

typedef struct {
    const plan *p;
    uint32_t unit, bins;             /* of the plan or of a reader; the bins that are needed */
    float *x, *y, *out;              /* room for two transforms; two hops of output */
    fourier_job job;
    uint32_t *heard, **room;         /* spectra of the input, and where that of each partition of the response lies */
    uint32_t *spare;                 /* only a reader's: the room that it fills */
    float *heard_unit[BANDS], *room_unit[BANDS]; /* what 1 in each of them stands for: a row for each band, one after the other */
    float *share;                    /* the gain of each partition */
    float *cut;                      /* the length whose slope is in the taps of each partition, 0 without, UNREAD before */
    float peak[BANDS];               /* of the last spectrum: with one for all, a loud bass would leave the highs few steps */
    uint32_t frame, done, band, part, hops; /* part: also the one that a reader reads; hops: since the start, up to 3 */
    uint32_t newest;                 /* the place of the last spectrum of the input among those of the band */
    uint32_t ready;                  /* partitions of the response that can be played */
    work now;
} stage;

/* An allpass: a line as long as its delay, and the place in it that is read and written next. */
typedef struct { float *line; uint32_t length, at; } allpass;

typedef struct {
    float v[PARAMS];
    accfir head;
    stage s[STAGES], reader[STAGES]; /* a reader has frames of its own and fills the room of its stage */
    fourier_plan plan;
    float *ring, *before;            /* input at 24 kHz; input waiting for the pre-delay */
    float down[2u * HALFBAND_TAPS + DSP_BLOCK], up[HALFBAND_TAPS + HALF], fetch[2u * HALFBAND_TAPS + DSP_BLOCK];
    allpass diffuser[DIFFUSERS];
    uint32_t spent;                  /* cycles of this block, by `costs` */
    uint32_t tick, written;          /* blocks so far; samples in `before` so far */
    uint32_t waits, next;            /* the pre-delay, and the one it goes over to while `open` rises to 1 */
    phase now;
    uint32_t reload, whole, taps, at, stage; /* of the response being read: its taps and those of 3 s; stage STAGES: all is read */
    float power[SLOTS];              /* as heard, of each slot: from some of its taps, and of all once it is read */
    float ear[2], sum;               /* of the slot being read */
    float slope;                     /* the length whose slope the taps being read get, 0 without */
    uint32_t sought;                 /* 1: every partition has the slope that Length asks for */
    uint32_t stale;                  /* `all`, the power of the slots with what Length leaves, is to be found again */
    float all;
    float norm, loud, open, wet, dry, side; /* gains; norm: the loudness that all responses share, loud: with `fade` */
    float fade;                      /* of the room, over 8 blocks: 0 while a response is read */
    svf low, high;
    /* All internal memory is in the state, whose size the file names. */
    uint32_t *rooms[SLOTS - 1u];     /* of the partitions of both stages */
    float lines[LINES], turns[3u * FRAME / 4u], near[NEAR];
} irverb;

static const blk_param params[PARAMS] = {
    [P_IR] = {0.0f, 65535.0f, 0.0f, PF_INT | PF_IR},
    [P_PRE] = {0.0f, 200.0f, 0.0f, 0u},
    [P_LENGTH] = {0.2f, 3.0f, 3.0f, 0u},
    [P_SPREAD] = {0.0f, 100.0f, 70.0f, PF_SMOOTH},
    [P_LOW] = {20.0f, 500.0f, 80.0f, PF_SMOOTH},
    [P_HIGH] = {1.0f, 18.0f, 12.0f, PF_SMOOTH},
    [P_MIX] = {0.0f, 100.0f, 30.0f, PF_SMOOTH},
    [P_LEVEL] = {-24.0f, 6.0f, 0.0f, PF_SMOOTH},
};

/* ---- the response ---- */

/* The same number between -1 and 1 for the same k: noise that can be read anywhere. */
/* TRLC-LINKS: REQ-SND-833 */
static float scatter(uint32_t k)
{
    k = (k ^ (k >> 15)) * 0x2C1B3C6Du;
    k = (k ^ (k >> 12)) * 0x297A2D39u;
    return (float)(int32_t)(k ^ (k >> 15)) * 4.6566129e-10f;
}

/* n taps of the built-in hall from tap `at`, both multiples of 16: reflections that grow dense over 54 ms, highs
 * that last 0.7 s, lows 2 s. */
/* TRLC-LINKS: REQ-SND-833 */
static void hall(float *x, uint32_t at, uint32_t n)
{
    float t = (float)(int32_t)at / DSP_FS_F, high = 0.10f * expf(-9.9f * t), low = 0.14f * expf(-3.45f * t);
    for (uint32_t k = at / 16u; k < (at + n) / 16u; k++) {
        float dark = scatter(k + 0x100000u), step = (scatter(k + 0x100001u) - dark) / 16.0f;
        for (uint32_t i = 16u * k; i < 16u * k + 16u; i++) {
            *x++ = high * scatter(i) + low * dark;
            dark += step;
            high *= 0.99979377f; /* exp(-9.9 / 48000) */
            low *= 0.99992813f;  /* exp(-3.45 / 48000) */
        }
    }
    x -= n;
    for (uint32_t i = at; i < at + n && i < SPARSE; i++, x++) /* the way to the nearest wall, and gaps at first */
        if (i < 480u || scatter(i + 0x200000u) > (float)(int32_t)i * (2.0f / SPARSE) - 1.0f)
            *x = 0.0f;
}

/* The response the user chose; 0 without one, or when the unit does not have it. */
/* TRLC-LINKS: REQ-SND-833 */
static const float *chosen(const irverb *s, uint32_t *words)
{
    const float *h = mod_resource((uint32_t)(int32_t)s->v[P_IR], RES_IR, words);
    return *words > 0u ? h : 0;
}

/* The taps that Length leaves of a response, or 3 s of a longer one; 0 when it leaves all. */
/* TRLC-LINKS: REQ-SND-833 */
static float length_of(const irverb *s)
{
    const float length = DSP_FS_F * s->v[P_LENGTH];
    return length < (float)(int32_t)s->whole ? length : 0.0f;
}

/* The height of tap i of a response that is cut to a length and fades over its last quarter. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
static float left(float length, float i)
{
    return length == 0.0f ? 1.0f : fmaxf(0.0f, fminf(1.0f, 4.0f - 4.0f * i / length));
}

/* The slot of tap i: 0 for the direct part, then one for each partition. */
/* TRLC-LINKS: REQ-SND-833 */
static uint32_t slot_of(uint32_t i)
{
    const plan *p = &plans[i >= plans[1].tap];
    return i < ACCFIR_TAPS ? 0u : p->slot + (i - p->tap) / (2u * p->hop);
}

/* The first tap of a partition. */
/* TRLC-LINKS: REQ-SND-833 */
static uint32_t tap_of(const stage *g, uint32_t part)
{
    return g->p->tap + part * 2u * g->p->hop;
}

/* The height of the middle of a partition. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static float middle(const stage *g, uint32_t part, float length)
{
    return left(length, (float)(int32_t)(tap_of(g, part) + g->p->hop));
}

/* The length whose slope a partition should have in its taps, and 0 for one that lies before the slope or after
 * the end: that needs none, whatever comes next. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
DSP_NOINLINE static float slope_of(const stage *g, uint32_t part, float length)
{
    const float from = (float)(int32_t)tap_of(g, part);
    return from < length && from + (float)(int32_t)(2u * g->p->hop) > 0.75f * length ? length : 0.0f;
}

/* The gain of a partition: 1 with its slope in it, and what stands in for that until it is read again. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
DSP_NOINLINE static float share_of(const irverb *s, const stage *g, uint32_t part)
{
    const float length = length_of(s), cut = g->cut[part];
    float share = 1.0f;
    if (cut != length)
        share = fminf(SHARE_MOST, middle(g, part, length) / fmaxf(0.1f, middle(g, part, cut)));
    return share;
}

/* Whether a partition can be exchanged for one with another slope without a click: when it is not heard yet, or when its
 * gain has become what stands in for that slope. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
DSP_NOINLINE static int arrived(const irverb *s, const stage *g, uint32_t part)
{
    return part >= g->ready || fabsf(share_of(s, g, part) - g->share[part]) < 0.02f;
}

/* n taps as they are played: 0 for one that is no number or far too high. */
/* TRLC-LINKS: REQ-SND-833 */
static void clean(float *x, uint32_t n)
{
    for (uint32_t i = 0; i < n; i++)
        x[i] = fabsf(x[i]) < 1.0e6f ? x[i] : 0.0f;
}

/* n taps from s->at into x, 0 past the end; 0 when the response was taken away meanwhile. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static uint32_t read_taps(irverb *s, float *x, uint32_t n)
{
    uint32_t words = 0, some = s->at < s->taps ? s->taps - s->at : 0u;
    const float *h = chosen(s, &words);
    if ((h ? words : BUILT_IN) != s->whole) { /* not the one that begin() found */
        s->reload = 1;
        return 0;
    }
    some = some < n ? some : n;
    if (h)
        shift(x, h + s->at, some);
    else
        hall(x, s->at, n);
    clear(x + some, n - some);
    clean(x, some);
    s->at += n;
    return 1;
}

/* The power of DSP_BLOCK taps as they are heard. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static float heard(float *ear, const float *x)
{
    float a = ear[0], b = ear[1], sum = 0.0f;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        a += EAR * (x[i] - a);
        b += EAR * (a - b);
        sum += b * b;
    }
    ear[0] = a;
    ear[1] = b;
    return sum;
}

/* The power of all slots. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void add_up(irverb *s)
{
    const float length = length_of(s);
    s->all = s->power[0];
    for (uint32_t k = 0; k < STAGES; k++)
        for (uint32_t i = 0; i < s->s[k].p->bands[0].parts; i++) {
            const float share = middle(&s->s[k], i, length);
            s->all += share * share * s->power[s->s[k].p->slot + i];
        }
    s->stale = 0;
}

/* The gain that makes a response as loud as any other. */
/* TRLC-LINKS: REQ-SND-833 */
static float evened(const irverb *s)
{
    return LOUDNESS / sqrtf(fmaxf(1.0e-12f, s->all));
}

/* A slot is read: its power is known and counts from the next block on, so an echo that the guess missed is known before
 * it sounds. */
/* TRLC-LINKS: REQ-SND-833 */
static void know(irverb *s, uint32_t slot)
{
    s->power[slot] = s->sum;
    s->sum = 0.0f;
    s->stale = 1;
}

/* Guesses the power of the slots, before the first tap sounds. */
/* TRLC-LINKS: REQ-SND-833 */
static void measure(irverb *s)
{
    float x[DSP_BLOCK];
    for (uint32_t k = 0; k < MEASURED && s->at < s->taps; k++) {
        const uint32_t slot = slot_of(s->at), step = s->at < CLOSELY ? 1u : SKIP;
        if (!read_taps(s, x, DSP_BLOCK))
            return;
        if (step > 1u)
            s->ear[0] = s->ear[1] = 0.0f;
        s->power[slot] += (float)(int32_t)step * heard(s->ear, x);
        s->at += (step - 1u) * DSP_BLOCK;
    }
    if (s->at < s->taps)
        return;
    s->at = 0;
    s->ear[0] = s->ear[1] = 0.0f;
    s->now = READ_HEAD;
}

/* Gives a block of taps from tap `at` on the slope of a length, if there is one. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
static void taper(float *x, uint32_t at, float length)
{
    const float step = length > 0.0f ? 4.0f / length : 0.0f;
    float height = 4.0f - step * (float)(int32_t)at;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        x[i] *= fmaxf(0.0f, fminf(1.0f, height));
        height -= step;
    }
}

/* The next block of taps on the slope of their partition, at half the rate. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
DSP_NOINLINE static uint32_t next_taps(irverb *s, float *to)
{
    float x[DSP_BLOCK];
    if (!read_taps(s, x, DSP_BLOCK))
        return 0;
    s->sum += heard(s->ear, x);
    taper(x, s->at - DSP_BLOCK, s->slope);
    halve(s->fetch, x, DSP_BLOCK, to);
    return 1;
}

/* Turns the reader to a partition. The filter that halves the rate reaches back into the taps before it, but not
 * into the direct part: the later one is heard alone at first, so that both add up at the seam. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
DSP_NOINLINE static void aim(irverb *s, uint32_t to, uint32_t part)
{
    float x[HALF];
    stage *g = &s->reader[to];
    s->stage = to;
    g->part = part;
    s->slope = slope_of(g, part, length_of(s));
    s->at = tap_of(g, part) - DSP_BLOCK;
    if (s->at < ACCFIR_TAPS)
        s->at += DSP_BLOCK;
    else
        (void)next_taps(s, x);
    s->sum = 0.0f;
}

/* TRLC-LINKS: REQ-SND-833 */
static void read_head(irverb *s)
{
    float x[DSP_BLOCK];
    for (uint32_t k = 0; k < HEARD && s->at < ACCFIR_TAPS; k++) { /* whole blocks, too */
        uint32_t from = s->at;
        if (!read_taps(s, x, DSP_BLOCK))
            return;
        for (uint32_t i = 0; i < DSP_BLOCK; i++)
            accfir_set(&s->head, from + i, x[i]);
        s->sum += heard(s->ear, x);
    }
    if (s->at < ACCFIR_TAPS)
        return;
    know(s, 0u);
    mem_zero(s->fetch, 2u * HALFBAND_TAPS + DSP_BLOCK);
    s->now = READ_FIRST;
}

/* Starts on the response the parameters name, or on the hall. */
/* TRLC-LINKS: REQ-SND-833 */
static void begin(irverb *s)
{
    uint32_t words = 0;
    s->whole = chosen(s, &words) ? words : BUILT_IN;
    s->taps = s->whole < LONGEST ? s->whole : LONGEST;
    s->reload = s->at = s->sought = 0;
    s->stage = STAGES;
    s->sum = s->ear[0] = s->ear[1] = 0.0f;
    mem_zero(s->power, SLOTS);
    s->now = MEASURE;
    for (uint32_t k = 0; k < STAGES; k++) {
        s->reader[k].now = GATHER;
        s->reader[k].done = s->reader[k].ready = s->reader[k].part = 0;
        s->s[k].ready = 0; /* a stage that stands still holds no place */
        for (uint32_t i = 0; i < s->s[k].p->bands[0].parts; i++)
            s->s[k].cut[i] = UNREAD;
    }
}

/* ---- the units of a stage ---- */

/* The places of a table with one for each partition of each band. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static uint32_t rows_of(const plan *p)
{
    return p->bands[0].parts + p->bands[1].parts + p->bands[2].parts;
}

/* n units done of `all`; after the last one the next work begins. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void did(stage *g, uint32_t n, uint32_t all)
{
    g->done += n;
    if (g->done >= all) {
        g->now++;
        g->done = 0;
    }
}

/* The next samples of the response into the first half of a frame; nothing follows them. */
/* TRLC-LINKS: REQ-SND-833 */
static void fetch(irverb *s, stage *g)
{
    for (uint32_t k = 0; k < SLICE / DSP_BLOCK; k++) {
        float *to = g->x + g->done;
        if (!next_taps(s, to))
            return;
        clear(to + g->p->hop, HALF);
        did(g, HALF, g->p->hop);
    }
}

/* The last two hops of the input into a frame. The first hop after a start fades in, in both frames that hold
 * it, so that no reflection begins with a click. A unit never crosses the end of the ring or the middle of the
 * frame. */
/* TRLC-LINKS: REQ-SND-833 */
static void gather(const irverb *s, stage *g)
{
    const uint32_t hop = g->p->hop, began = s->tick * HALF & ~(hop - 1u); /* when this hop did */
    const uint32_t since = g->hops + (g->done >= hop); /* hops from the start to here: 1 before it, 2 the first */
    float *x = g->x + g->done, level = g->p->per_hop * (float)(int32_t)(g->done & (hop - 1u));
    if (since == 1u)
        clear(x, g->p->unit);
    else
        shift(x, s->ring + ((began - 2u * hop + g->done) & (RING - 1u)), g->p->unit);
    if (since == 2u)
        for (uint32_t i = 0; i < g->p->unit; i++) {
            x[i] *= level;
            level += g->p->per_hop;
        }
    did(g, g->p->unit, 2u * hop);
}

/* TRLC-LINKS: REQ-SND-833 */
static void pass(const irverb *s, stage *g)
{
    if (g->done == 0u) { /* the frame is in x at first; join() leaves its transform in the job's y */
        g->job = g->now == FORWARD ? fourier_begin(&s->plan, g->x, g->y, g->p->hop) : fourier_begin(&s->plan, g->job.y, g->job.x, g->p->hop);
        g->job.parts = g->p->passes;
    }
    g->done++;
    if (fourier_pass(&g->job, &s->plan))
        did(g, 0u, 0u);
}

/* The real frame's bins k.. from the transform of its even and odd samples; the other way round
 * (`back`) the sum of products becomes such a transform. a and b are bins k and hop - k. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void part_bins(stage *g, const float *restrict from, float *restrict to, float back)
{
    const uint32_t hop = g->p->hop, end = g->done + g->unit;
    const float turn_re = g->p->turn_re, turn_im = g->p->turn_im;
    for (uint32_t k = g->done; k < end; k += PIECE) {
        float *of = &g->peak[(k >= g->p->bands[1].from) + (k >= g->p->bands[2].from)], peak = *of;
        float angle = 3.1415927f * (float)(int32_t)k * g->p->per_hop, c = cosf(angle), d = sinf(angle);
        for (uint32_t i = k; i < k + PIECE; i++) {
            const float *a = from + 2u * i, *b = from + 2u * ((hop - i) & (hop - 1u));
            float er = 0.5f * (a[0] + b[0]), ei = 0.5f * (a[1] - b[1]), or = 0.5f * (a[1] + b[1]), oi = 0.5f * (b[0] - a[0]);
            float re = er + back * (or * c + back * oi * d), im = ei + back * (oi * c - back * or * d), t = c;
            to[2u * i] = re;
            to[2u * i + 1u] = im;
            peak = fmaxf(peak, fmaxf(fabsf(re), fabsf(im)));
            c = c * turn_re - d * turn_im;
            d = d * turn_re + t * turn_im;
        }
        *of = peak;
    }
}

/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void split(stage *g)
{
    if (g->done == 0u)
        for (uint32_t i = 0; i < BANDS; i++)
            g->peak[i] = 1.0e-9f;
    part_bins(g, g->job.x, g->job.y, 1.0f);
    if (g->done == 0u) { /* bin `hop`, 12 kHz, is real as bin 0 is, and takes the place of its imaginary part */
        g->job.y[1] = g->job.x[0] - g->job.x[1];
        g->peak[0] = fmaxf(g->peak[0], fabsf(g->job.y[1]));
    }
    did(g, g->unit, g->bins);
}

/* TRLC-LINKS: REQ-SND-833 */
static void join(stage *g)
{
    float *sum = g->job.x, *to = g->job.y;
    const float first = 0.5f * sum[0], last = 0.5f * sum[1];
    part_bins(g, sum, to, -1.0f);
    if (g->done == 0u) { /* bins 0 and `hop` */
        to[0] = first + last;
        to[1] = first - last;
    }
    did(g, g->p->unit, g->p->hop);
}

/* Two numbers of -1..1 in a word, and back. */
/* TRLC-LINKS: REQ-SND-833 */
static uint32_t pack(float re, float im)
{
    return (uint32_t)(int32_t)(32767.0f * re) << 16 | ((uint32_t)(int32_t)(32767.0f * im) & 0xFFFFu);
}

/* The bins that partition `part` of the response has. */
/* TRLC-LINKS: REQ-SND-833 */
static uint32_t width_of(const plan *p, uint32_t part)
{
    uint32_t top = 0;
    for (uint32_t i = 0; i < BANDS; i++)
        if (part < p->bands[i].parts)
            top = p->bands[i].to;
    return top;
}

/* Stores the bins of the last spectrum, a reader in its spare room and a stage those of the input in the place of the oldest frame, and empties the
 * sum that comes next. A partition with fewer bins than the hop has fades out near its highest one. That smears it
 * over its ends, which is heard as a buzz, so one with all bins does not. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void store(stage *g)
{
    const float *z = g->job.y;
    const uint32_t end = g->done + g->unit, width = g->spare ? g->bins : g->p->hop;
    const float slope = width < g->p->hop ? 8.0f / (float)(int32_t)width : 1.0f;
    for (uint32_t i = 0; i < BANDS; i++) {
        const band *b = &g->p->bands[i];
        const uint32_t from = b->from > g->done ? b->from : g->done, last = b->to < end ? b->to : end;
        const uint32_t part = g->spare ? g->part : g->frame % b->parts;
        const float to_one = 1.0f / g->peak[i];
        uint32_t *to = g->spare ? g->spare + b->from : g->heard + b->at + part * (b->to - b->from);
        if (part >= b->parts)
            continue;
        for (uint32_t k = from; k < last; k++) {
            const float w = to_one * fminf(1.0f, slope * (float)(int32_t)(width - k));
            to[k - b->from] = pack(w * z[2u * k], w * z[2u * k + 1u]);
        }
        if (!g->spare)
            g->heard_unit[i][part] = g->peak[i] * (1.0f / 32767.0f);
    }
    if (!g->spare) {
        clear(g->job.x + 2u * g->done, 2u * g->unit);
        g->band = g->part = 0;
    }
    did(g, g->unit, g->bins);
}

/* A piece from external memory, which gives two words at a time in a loop that does nothing else. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void near(uint32_t *restrict to, const uint32_t *restrict from)
{
    for (uint32_t i = 0; i < PIECE; i++)
        to[i] = from[i];
}

/* Adds a piece of a partition's bins times those of the input that is as old. */
/* TRLC-LINKS: REQ-SND-833 */
static void add_piece(stage *g, const band *b, uint32_t width)
{
    const uint32_t frame = g->newest >= g->part ? g->newest - g->part : g->newest + b->parts - g->part;
    const uint32_t *h = g->room[g->part] + b->from + g->done;
    const uint32_t *v = g->heard + b->at + frame * width + g->done;
    const float w = g->share[g->part] * g->room_unit[g->band][g->part] * g->heard_unit[g->band][frame];
    float *restrict sum = g->job.x + 2u * (b->from + g->done);
    uint32_t taps[PIECE], heard[PIECE];
    const float last = sum[1], both = w * (float)((int32_t)(*h << 16) >> 16) * (float)((int32_t)(*v << 16) >> 16);
    near(taps, h);
    near(heard, v);
    for (uint32_t i = 0; i < PIECE; i++) {
        uint32_t p = taps[i], q = heard[i];
        float a = (float)((int32_t)p >> 16), c = (float)((int32_t)q >> 16);
        float e = (float)((int32_t)(p << 16) >> 16), d = (float)((int32_t)(q << 16) >> 16);
        sum[2u * i] += w * (a * c - e * d);
        sum[2u * i + 1u] += w * (a * d + e * c);
    }
    if (b->from + g->done == 0u) { /* the two real bins in the first place: each times its own */
        sum[0] += both;
        sum[1] = last + both;
    }
}

/* The gains of the partitions go towards what Length leaves of each, a step in a hop. */
/* TRLC-LINKS: REQ-SND-833 */
static void share_out(const irverb *s, stage *g)
{
    for (uint32_t k = 0; k < g->p->bands[0].parts; k++)
        g->share[k] += fmaxf(-SHARE_STEP, fminf(SHARE_STEP, share_of(s, g, k) - g->share[k]));
}

/* The next pieces of all bands and partitions that are ready; the large stage leaves one out while the small one
 * multiplies. */
/* TRLC-LINKS: REQ-SND-833 */
static void multiply(irverb *s, stage *g)
{
    uint32_t n = g != s->s && s->s[0].now == MULTIPLY;
    if ((g->band | g->part | g->done) == 0u) { /* as late as possible, but not in the middle */
        g->ready = s->reader[g - s->s].ready;
        s->spent += g->p->bands[0].parts * A_SHARE;
        share_out(s, g);
    }
    if (g->ready == 0u && s->tick * HALF >= g->p->hop) { /* a new response, not read this far: this hop was too early */
        g->hops = 0;
        for (uint32_t i = 0; i < BANDS; i++)
            g->heard_unit[i][g->frame % g->p->bands[i].parts] = 0.0f;
    }
    while (n < g->p->pieces && g->now == MULTIPLY) {
        const band *b = &g->p->bands[g->band];
        if ((g->part | g->done) == 0u)
            g->newest = g->frame % b->parts;
        if (g->part < g->ready) {
            add_piece(g, b, b->to - b->from);
            s->spent += A_PIECE;
            n++;
            g->done += PIECE;
            if (g->done < b->to - b->from)
                continue;
            g->done = 0;
            g->part++;
        }
        if (g->part < b->parts && g->part < g->ready)
            continue;
        g->part = 0;
        if (++g->band == BANDS)
            g->now = JOIN;
    }
}

/* The second half of the frame is the output of the next hop. The transform ran forwards, so time runs
 * backwards in it. */
/* TRLC-LINKS: REQ-SND-833 */
static void give(stage *g)
{
    const uint32_t hop = g->p->hop, n = g->p->unit / 2u, last = (hop - g->done) / 2u;
    const float *restrict z = g->job.x, w = 2.0f * g->p->per_hop; /* a tap at half the rate stands for two */
    float *restrict to = g->out + (g->frame & 1u) * hop + g->done;
    for (uint32_t i = 0; i < n; i++) {
        uint32_t k = (last - i) & (hop - 1u);
        *to++ = w * z[2u * k];
        *to++ = w * z[2u * k + 1u];
    }
    did(g, 2u * n, hop);
}

/* TRLC-LINKS: REQ-SND-833 */
static void unit(irverb *s, stage *g)
{
    s->spent += costs[g - s->s][g->now];
    switch (g->now) {
    case GATHER: gather(s, g); break;
    case FORWARD:
    case INVERSE: pass(s, g); break;
    case SPLIT: split(g); break;
    case PACK: store(g); break;
    case MULTIPLY: multiply(s, g); break;
    case JOIN: join(g); break;
    case GIVE: give(g); break;
    default: break;
    }
}

/* The response is read: the stages begin at their next hop, and nothing is left of the last one. The head has
 * heard the input all the time. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void start(irverb *s)
{
    mem_zero(s->up, HALFBAND_TAPS + HALF);
    for (uint32_t k = 0; k < STAGES; k++) {
        s->s[k].now = REST;
        s->s[k].hops = 0;
        mem_zero(s->s[k].heard_unit[0], rows_of(s->s[k].p));
    }
    add_up(s);
    s->norm = evened(s);
    s->now = PLAY;
}

/* A reader's frame lies in external memory, where a pass over it would cost five times as much. So its transform
 * is done in two steps, on short lines that fit into internal memory (D. H. Bailey, "FFTs in external or
 * hierarchical memory", J. Supercomputing 4, 1990): the frame is a table of `high` rows and `wide` columns. */

/* Lines of n values, `apart` floats from each other in x and `far` in y; the next line begins `next` floats later in x
 * and one value later in y. Value k of a result is turned back by k times the angle whose cosine and sine lie at
 * `turn`. */
typedef struct {
    const float *x, *turn;
    float *y;
    uint32_t n, apart, far, next, next_turn;
} table;

/* The transforms of `count` lines from t on. */
/* TRLC-LINKS: REQ-SND-833 */
static void far_lines(const fourier_plan *roots, table *t, uint32_t count)
{
    float room[4u * LINE];
    const uint32_t n = t->n, apart = t->apart, far = t->far;
    const fourier_job begin = fourier_begin(roots, room, room + 2u * n, n);
    for (uint32_t i = 0; i < count; i++) {
        const float *from = t->x, *z, turn_re = t->turn[0], turn_im = t->turn[1];
        float *to = t->y, c = 1.0f, d = 0.0f;
        fourier_job job = begin;
        for (uint32_t k = 0; k < n; k++) {
            room[2u * k] = from[0];
            room[2u * k + 1u] = from[1];
            from += apart;
        }
        while (!fourier_pass(&job, roots)) {}
        z = job.x;
        for (uint32_t k = 0; k < n; k++) {
            const float re = z[2u * k], im = z[2u * k + 1u], last = c;
            to[0] = re * c + im * d;
            to[1] = im * c - re * d;
            to += far;
            c = c * turn_re - d * turn_im;
            d = d * turn_re + last * turn_im;
        }
        t->x += t->next;
        t->y += 2u;
        t->turn += t->next_turn;
    }
}

/* The next columns, from x to y, or the next rows of what they have become, back into x as columns. */
/* TRLC-LINKS: REQ-SND-833 */
static void far_transform(const fourier_plan *roots, stage *g, const errand *e)
{
    const uint32_t wide = 2u * e->wide;
    uint32_t line = g->done, count = e->columns;
    table t = {g->x, roots->turns, g->y, e->high, wide, wide, 2u, e->turn};
    if (line >= e->wide) {
        t = (table){g->y, roots->turns, g->x, e->wide, 2u, 2u * e->high, wide, 0u};
        line -= e->wide;
        count = e->rows;
    }
    t.x += line * t.next;
    t.y += 2u * line;
    t.turn += line * t.next_turn;
    far_lines(roots, &t, count);
    g->job.x = g->x;
    g->job.y = g->y;
    did(g, count, e->wide + e->high);
}

/* The partition that is read takes its place, and its forerunner's is spare; 0 while the stage still multiplies with
 * that. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
static int settle(irverb *s, stage *reader)
{
    stage *g = &s->s[s->stage];
    const uint32_t part = reader->part;
    uint32_t *const last = g->room[part];
    if ((g->now == MULTIPLY && part < g->ready) || !arrived(s, g, part))
        return 0;
    g->room[part] = reader->spare;
    reader->spare = last;
    for (uint32_t i = 0; i < BANDS && part < g->p->bands[i].parts; i++)
        g->room_unit[i][part] = reader->peak[i] * (1.0f / 32767.0f);
    g->cut[part] = s->slope;
    g->share[part] = share_of(s, g, part);
    return 1;
}

/* After a partition: what comes next is to be found. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
static void read_next(irverb *s, stage *reader)
{
    s->stage = STAGES;
    if (reader->part < reader->ready)
        return;
    know(s, reader->p->slot + reader->part);
    reader->ready++;
    if (s->now == READ_FIRST && s->reader[0].ready == EARLY)
        start(s);
}

/* The next unit of reading a partition. */
/* TRLC-LINKS: REQ-SND-833 */
static void read_tail(irverb *s)
{
    stage *g = &s->reader[s->stage];
    if (g->now == GATHER) {
        g->bins = width_of(g->p, g->part);
        fetch(s, g);
    } else if (g->now == FORWARD) {
        far_transform(&s->plan, g, &errands[s->stage]);
    } else if (g->now == SPLIT) {
        split(g);
    } else if (g->now == PACK) {
        store(g);
    } else if (settle(s, g)) {
        g->now = GATHER;
        read_next(s, g);
    }
}

/* Turns the reader to the first partition that is not read, or that has another slope than Length asks for. One whose
 * gain is still on its way is left for later. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
static void seek(irverb *s)
{
    const float length = length_of(s);
    s->sought = 1;
    for (uint32_t k = 0; k < STAGES; k++)
        for (uint32_t i = 0; i < s->s[k].p->bands[0].parts; i++)
            if (slope_of(&s->s[k], i, length) != s->s[k].cut[i]) {
                s->sought = 0;
                if (arrived(s, &s->s[k], i)) {
                    aim(s, k, i);
                    return;
                }
            }
}

/* The next unit of what is to be read. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void read_on(irverb *s)
{
    if (s->now == WAIT || s->reload)
        begin(s);
    else if (s->now == MEASURE)
        measure(s);
    else if (s->now == READ_HEAD)
        read_head(s);
    else if (s->stage == STAGES)
        seek(s);
    else
        read_tail(s);
}

/* What the next unit of reading costs; 0 when there is nothing to read, or not yet: a response that is taken away is let
 * fade first. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-852 */
static uint32_t cost_of(const irverb *s)
{
    if (s->now < PLAY)
        return A_LOOK;
    if (s->reload)
        return 0;
    if (s->stage == STAGES)
        return s->sought ? 0u : A_SEEK;
    return reader_costs[s->reader[s->stage].now];
}

/* Reads in process() with what is left of the block. */
/* TRLC-LINKS: REQ-SND-833 */
static void read_beside(irverb *s)
{
    for (;;) {
        const uint32_t cost = cost_of(s);
        if (cost == 0u || s->spent + cost > ALLOWED)
            return;
        s->spent += cost;
        read_on(s);
    }
}

/* Outside the audio path, before the first block: 1 until the first note can sound. */
/* TRLC-LINKS: REQ-SND-833 */
static int idle(void *state)
{
    irverb *s = state;
    if (s->tick > 0u || (s->now == PLAY && !s->reload))
        return 0;
    read_on(s);
    return s->now != PLAY;
}

/* ---- playing ---- */

/* Takes a block of input at 24 kHz and gives one of the stage's output, two hops later. */
/* TRLC-LINKS: REQ-SND-833 */
static void run_stage(irverb *s, stage *g, float *y)
{
    const uint32_t hop = g->p->hop, at = s->tick * HALF & (hop - 1u);
    const float *out;
    uint32_t units = g->p->units;
    if (at == 0u) {
        g->frame++;
        g->hops = g->hops < 3u ? g->hops + 1u : 3u;
        g->now = GATHER;
        g->done = 0;
    }
    if (g->now == MULTIPLY)
        units = 1;
    for (; units > 0u; units--) {
        unit(s, g);
        if (g->now == MULTIPLY) /* the products are begun in a block of their own */
            break;
    }
    if (g->hops < 2u)
        return;
    out = g->out + (~g->frame & 1u) * hop + at;
    for (uint32_t i = 0; i < HALF; i++)
        y[i] += out[i];
}

/* Adds the later part of the room to y. */
/* TRLC-LINKS: REQ-SND-833 */
static void add_stages(irverb *s, float *y)
{
    float late[HALF] = {0.0f};
    for (uint32_t k = 0; k < STAGES; k++)
        run_stage(s, &s->s[k], late);
    twice(s->up, late, HALF, y);
}

/* The next step of the door of the room that opens or closes over 8 blocks: 0 is closed, 1 open. */
/* TRLC-LINKS: REQ-SND-833 */
static float swing(float door, int open)
{
    return open ? fminf(1.0f, door + 0.125f) : fmaxf(0.0f, door - 0.125f);
}

/* The mono input, later by the pre-delay. A new one is heard more and more, the last one less and less. */
/* TRLC-LINKS: REQ-SND-833 */
static void wait(irverb *s, float *const *in, float *restrict x)
{
    const float *left = in[0], *right = in[1];
    float *restrict to = s->before + (s->written & (BEFORE - 1u)), open;
    const float *last, *next;
    if (s->open >= 1.0f) {
        s->waits = s->next;
        s->next = DSP_BLOCK * (uint32_t)(int32_t)(1.5f * s->v[P_PRE]);
        s->open = 0.0f;
    }
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        to[i] = 0.5f * (left[i] + right[i]);
    if (s->tick == 0u) /* nothing sounds yet that could click */
        s->waits = s->next;
    last = s->before + ((s->written - s->waits) & (BEFORE - 1u));
    next = s->before + ((s->written - s->next) & (BEFORE - 1u));
    open = s->open;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        x[i] = last[i] + open * (next[i] - last[i]);
        open += DOOR_STEP / DSP_BLOCK;
    }
    s->open = open;
    s->written += DSP_BLOCK;
}

/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void diffuse(allpass *a, float *restrict side)
{
    float *restrict line = a->line;
    const uint32_t length = a->length;
    uint32_t at = a->at;
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        const float old = line[at], in = side[i] + 0.6f * old;
        line[at] = in;
        side[i] = old - 0.6f * in;
        at = at + 1u < length ? at + 1u : 0u;
    }
    a->at = at;
}

/* What the two sides differ by: the room again, through allpasses. Their sum stays the response. */
/* TRLC-LINKS: REQ-SND-833 */
static void widen(irverb *s, const float *y, float *side)
{
    shift(side, y, DSP_BLOCK);
    for (uint32_t k = 0; k < DIFFUSERS; k++)
        diffuse(&s->diffuser[k], side);
}

/* The lines of the diffusers, the last and longest in external memory; 0 without. */
/* TRLC-LINKS: REQ-SND-833 */
static int lay_lines(irverb *s)
{
    static const uint32_t length[DIFFUSERS] = {149u, 223u, 331u, 479u};
    float *line = s->lines;
    for (uint32_t k = 0; k < DIFFUSERS; k++) {
        s->diffuser[k].length = length[k];
        s->diffuser[k].line = line;
        line += length[k];
    }
    line = mem_alloc(length[DIFFUSERS - 1u] * (uint32_t)sizeof(float), MEM_EXT);
    s->diffuser[DIFFUSERS - 1u].line = line;
    return line != 0;
}

/* Sets the cut whose parameter is `i`. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void tune(irverb *s, uint32_t i)
{
    s->spent += A_CUT;
    svf_set(i == P_LOW ? &s->low : &s->high, i == P_LOW ? s->v[P_LOW] : 1000.0f * s->v[P_HIGH]);
}

/* One copy of the filter for both cuts. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static void tone(svf *f, svf_kind kind, float *y)
{
    svf_run(f, kind, y);
}

/* Silence everywhere. */
/* TRLC-LINKS: REQ-SND-833 */
static void clear_history(void *state)
{
    irverb *s = state;
    mem_zero(s->ring, HISTORY);
    mem_zero(s->down, 2u * HALFBAND_TAPS + DSP_BLOCK);
    for (uint32_t k = 0; k < DIFFUSERS; k++)
        mem_zero(s->diffuser[k].line, s->diffuser[k].length);
    svf_clear(&s->low);
    svf_clear(&s->high);
    accfir_clear(&s->head);
    if (s->now == PLAY)
        start(s);
}

/* A row for each band, as long as the band has partitions, from `line` on; the end of the last one. */
/* TRLC-LINKS: REQ-SND-833 */
DSP_NOINLINE static float *rows(float **row, const plan *p, float *line)
{
    for (uint32_t i = 0; i < BANDS; i++) {
        row[i] = line;
        line += p->bands[i].parts;
    }
    return line;
}

/* Memory of a stage and its reader, the internal one from `near` on; the end of that, or 0 without the external one. Both
 * readers use the same frames, the first two of four, and the output of each stage has one of the others. */
/* TRLC-LINKS: REQ-SND-833 */
static float *prepare(irverb *s, uint32_t k, float *near)
{
    const plan *p = &plans[k];
    const uint32_t hop = p->hop, parts = p->bands[0].parts;
    stage *g = &s->s[k], *reader = &s->reader[k];
    float *frames = s->ring + HISTORY;
    uint32_t *far = mem_alloc((p->words + (parts + 1u) * hop) * (uint32_t)sizeof(uint32_t), MEM_EXT);
    if (!far)
        return 0;
    g->p = reader->p = p;
    g->unit = p->unit;
    g->bins = hop;
    g->x = near;
    g->y = near + 2u * hop;
    g->out = frames + (2u + k) * FRAME;
    g->share = rows(g->room_unit, p, rows(g->heard_unit, p, near + 4u * hop));
    g->cut = g->share + parts;
    g->heard = far;
    far += p->words;
    g->room = s->rooms + p->slot - 1u;
    for (uint32_t i = 0; i < parts; i++, far += hop)
        g->room[i] = far;
    reader->spare = far;
    reader->unit = PIECE;
    reader->x = frames;
    reader->y = frames + FRAME;
    return g->cut + parts;
}

/* All memory; 0 without. */
/* TRLC-LINKS: REQ-SND-833 */
static int take(irverb *s)
{
    float *near = s->near;
    s->ring = mem_alloc((HISTORY + 4u * FRAME) * (uint32_t)sizeof(float), MEM_EXT);
    if (!s->ring || !accfir_init(&s->head) || !lay_lines(s))
        return 0;
    for (uint32_t k = 0; k < STAGES && near; k++)
        near = prepare(s, k, near);
    return near == s->near + NEAR;
}

/* TRLC-LINKS: REQ-SND-833 */
static int init(void *state)
{
    irverb *s = state;
    const int all = take(s);
    if (all) {
        s->before = s->ring + RING;
        s->plan = fourier_lay_out(s->turns, plans[STAGES - 1u].hop);
        for (uint32_t i = 0; i < PARAMS; i++)
            s->v[i] = params[i].def;
        tune(s, P_LOW);
        tune(s, P_HIGH);
        s->reload = 1;
        s->open = 1.0f;
    }
    return all;
}

/* TRLC-LINKS: REQ-SND-833 */
static void param(void *state, uint32_t i, float v)
{
    irverb *s = state;
    if (s->v[i] == v)
        return;
    s->v[i] = v;
    if (i == P_IR)
        s->reload = 1;
    if (i == P_LENGTH) {
        s->stale = 1;
        s->sought = 0;
    }
    if (i == P_LOW || i == P_HIGH)
        tune(s, i);
}

/* The gain glides to the loudness that is known by now, and down at once: a missed echo must not blare. */
/* TRLC-LINKS: REQ-SND-833 */
static void follow(irverb *s)
{
    float off;
    if (s->stale) {
        s->spent += SLOTS * A_SHARE;
        add_up(s);
    }
    off = evened(s) - s->norm;
    s->norm += (off < 0.0f ? 0.25f : 0.03f) * off;
}

/* The dry sound, and the room on both sides. */
/* TRLC-LINKS: REQ-SND-833 */
static void blend(irverb *s, float *const *in, float *y, float *const *out)
{
    float level = from_db(s->v[P_LEVEL]), mix = 0.02f * s->v[P_MIX], spread = 0.01f * s->v[P_SPREAD];
    float loud = level * fminf(1.0f, mix) / sqrtf(1.0f + spread * spread);
    float dry = s->dry, wet = s->wet, wide = s->side, side[DSP_BLOCK];
    const float dry_step = (level * fminf(1.0f, 2.0f - mix) - dry) / DSP_BLOCK;
    const float wet_step = (loud - wet) / DSP_BLOCK, wide_step = (loud * spread - wide) / DSP_BLOCK;
    const float *left = in[0], *right = in[1];
    float *to_left = out[0], *to_right = out[1];
    widen(s, y, side);
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        float one = dry * left[i], other = dry * right[i], middle = wet * y[i], apart = wide * side[i];
        to_left[i] = one + middle + apart;
        to_right[i] = other + middle - apart;
        dry += dry_step;
        wet += wet_step;
        wide += wide_step;
    }
    s->wet = wet;
    s->side = wide;
    s->dry = dry;
}

/* TRLC-LINKS: REQ-SND-833 */
static void process(void *state, float *const *in, float *const *out, uint32_t n)
{
    irverb *s = state;
    float x[DSP_BLOCK], y[DSP_BLOCK];
    (void)n; /* always DSP_BLOCK */
    s->spent += A_BLOCK;
    wait(s, in, x);
    accfir_run(&s->head, x, y);
    if (s->now == PLAY)
        add_stages(s, y);
    halve(s->down, x, DSP_BLOCK, s->ring + (s->tick++ * HALF & (RING - 1u)));
    tone(&s->low, SVF_HIGH, y);
    tone(&s->high, SVF_LOW, y);
    s->fade = swing(s->fade, s->now == PLAY && !s->reload);
    if (s->now == PLAY)
        follow(s);
    ramp_gain(y, &s->loud, s->fade * s->norm); /* before the sides: they ring on as loud as the room was */
    blend(s, in, y, out);
    if (s->reload && s->fade == 0.0f)
        s->now = WAIT;
    read_beside(s);
    s->spent = 0; /* what the parameters cost before the next block counts for that one */
}

const blk_class module_class = {
    .n_in = 2,
    .n_out = 2,
    .n_params = PARAMS,
    .params = params,
    .state_size = (uint32_t)sizeof(irverb),
    .init = init,
    .param = param,
    .process = process,
    .idle = idle,
    .reset = clear_history,
};
