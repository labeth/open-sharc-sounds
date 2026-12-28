/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
 * Guitar to MIDI: the state and small maths. */
#ifndef G2M_STATE_H
#define G2M_STATE_H

#include "block.h"

#define HISTORY   736u         /* decimated samples kept */
#define KEEP      480u         /* of them, after a move: longest lag + window + one block */
#define LAG_MIN   4u
#define LAG_GUIT  170u         /* 70.6 Hz at 12 kHz: a low D that is up to half a semitone flat */
#define LAG_BASS  204u         /* 29.4 Hz at 6 kHz: the low B of a five-string bass */
#define LAGS      (LAG_BASS + 2u)
#define REST      736u         /* the rest under a ringing note: 60 ms */
#define TRAIL     48u          /* blocks of pitch history: 32 ms */
#define RECENT    8u           /* blocks of level history: 5 ms */
#define PAST      80u          /* pairs of blocks of level history that tell a gap: 107 ms */
#define GAP       45u          /* of them, before a note, in which a gap counts: 60 ms */
#define NO_RISE   1000u        /* the treble has not risen since the onset */
#define HANDLING     0.08f     /* of the level of the playing: what is softer is not played */
#define SPAN         0.5f      /* pairs of blocks in which a level is taken, per block of a period: one period */
#define RISEN        0.575f    /* out of a gap: the level before was under that part of the new one, 5 dB */
#define STAYS        0.63f     /* a new note keeps that part of its level, 4 dB, */
#define BEFORE       8u        /* against its level from so many pairs of blocks before it on: 11 ms, */
#define CHECK        30u       /* for so many blocks: 20 ms; */
#define CHECKED      14u       /* so many are enough when the next note comes: 9 ms */
#define LONG_CHECK   48u       /* what may be the fretting finger or a string that is left: 32 ms, */
#define STAYS_LONG   0.48f     /* in which a real note falls by up to 6 dB */
#define OLD          750u      /* a note that has sounded for 0.5 s: a stir of its string is no new note */
#define TREBLE       0.75f     /* a pick is loud and brings treble: log2(level / playing) and so much of
                                * log2(treble / treble before) add up to more than this: -4 dB */
#define PICKED       (-0.66f)
#define HEADS_FOR    14.0f     /* blocks that the pitch of a new note is thought ahead: 9 ms */
#define DEAD         90u       /* a dead note has no pitch for 60 ms */
#define SETTLED      75u       /* on a bass no wait goes beyond 50 ms from the onset */
#define IN_PHASE     0.3f      /* a sounding note that leaves less of the input unexplained goes on */
#define SLUR_KEEPS   0.55f     /* a slur lets no period have less than that part of the energy before it, */
#define SLUR_QUARTER 0.15f     /* and no quarter of a period less than this; */
#define SLUR_RISE    2.6f      /* it gets less than so many times the level before it */

enum { P_SENS, P_RANGE, P_DYNAMICS, P_PITCH, P_OCTAVE, P_THRU,
       P_LEGATO, P_JOINED, P_HOLD, P_SOFTEST, P_SPEED, P_TUNING, P_COUNT };
enum { ONSET_NONE, ONSET_PICK, ONSET_BREAK };

typedef struct { float b0, b1, b2, a1, a2, z1, z2; } biquad;

/* The input stage: filters and the levels taken from them. */
typedef struct {
    biquad hp, lp1, lp2, treble;
    float pick, level;         /* this block's peaks: above 2.5 kHz, and of the filtered input */
    float pick_env, level_env; /* falling peaks before this block */
    float fall;                /* falling peak of the level, 13 ms */
    float loud;                /* level of the playing, falls 3 dB a second */
    float recent[RECENT];
    float now;                 /* peak of the last RECENT blocks */
    float past[PAST];          /* peaks of pairs of blocks */
    float pick_keep, level_keep, fall_keep;   /* their fall per block, slower than from one period to the next */
} front;

/* A track of a pitch over successive blocks. */
typedef struct { float pitch; uint32_t blocks; } streak;

/* The onset being worked on. */
typedef struct {
    uint32_t armed;            /* waits for its pitch */
    uint32_t broken;           /* only a break in the period, not a pick */
    uint32_t since;            /* blocks since the onset */
    uint32_t rise;             /* `since` when the treble last rose, or NO_RISE */
    float peak, before;        /* level since the onset, and just before it */
    float treble, old_treble;  /* the same above 2.5 kHz */
    float mean_break;          /* running mean of the period error */
    streak seen;
} onset;

/* The input less the continued old note, from the onset on. */
typedef struct {
    float x[REST], energy[REST + 1u], d[LAGS];
    float edge, period;        /* where the old note's clean samples end; its period */
    uint32_t n, used;
    streak seen;
} rest;

/* A note that did not rise out of a gap. A string that is stopped by a pick or a finger gives a short
 * burst in its last moment, which has a pitch as well; it is known by what follows. */
typedef struct {
    uint32_t left, wait;       /* blocks still to wait, 0 = none; of so many */
    uint32_t span;             /* pairs of blocks of one period */
    uint32_t cut;              /* whether another onset came before the time was over */
    float pitch, top;          /* its pitch, and the loudest span so far */
} doubt;

/* The sounding note. */
typedef struct {
    uint32_t on;               /* its MIDI number + 1, 0 = none */
    float base, pitch, bent, peak;
    uint32_t blocks, lost;
    streak jump;
    float trail[TRAIL];
} note;

typedef struct {
    float p[P_COUNT];
    float x[HISTORY];          /* linear history, moved down when full */
    float energy[HISTORY];     /* sum of x[0..i]^2 since the last move */
    float d[LAGS], nd[LAGS];   /* the difference over the window, and normalised */
    uint32_t window[LAGS];
    uint32_t end;              /* samples in x */
    uint32_t dec, lag_max, renew, tick;
    float rate;
    front in;
    onset o;
    rest r;
    doubt q;
    note v;
} g2m;

/* ---- small maths ---- */

/* TRLC-LINKS: REQ-SND-860 */
DSP_NOINLINE static float log2_(float v)
{
    fu32 u;
    float m;
    float e;
    u.f = v;
    e = (float)((int32_t)(u.u >> 23) - 127);
    u.u = (u.u & 0x007fffffu) | 0x3f800000u;
    m = u.f;
    /* least squares on [1, 2), error under 5.1e-6 (0.06 cents) */
    return e + (((((-0.0248259844f * m + 0.266862768f) * m - 1.2342799f) * m + 3.21886981f) * m
                 - 5.26415552f) * m + 6.06585886f) * m - 3.02832497f;
}

/* TRLC-LINKS: REQ-SND-860 */
DSP_NOINLINE static float exp2_(float v)
{
    fu32 u;
    int32_t i = (int32_t)(v + 64.0f) - 64;
    float f = v - (float)i;
    u.i = (i + 127) << 23;
    return u.f * (1.0f + f * (0.6951786f + f * (0.2274112f + f * 0.0774102f)));
}

/* TRLC-LINKS: REQ-SND-860 */
static float clampf(float v, float lo, float hi)
{
    return v < lo ? lo : v > hi ? hi : v;
}

/* TRLC-LINKS: REQ-SND-860 */
static float absf(float v) { return v < 0.0f ? -v : v; }

/* The pitch (MIDI note number with a fraction) of a period in decimated samples, and back.
 * TRLC-LINKS: REQ-SND-860 */
static float pitch_of(const g2m *g, float period)
{
    return 69.0f + 12.0f * log2_(g->rate / (period * g->p[P_TUNING]));
}

/* TRLC-LINKS: REQ-SND-860 */
static float period_of(const g2m *g, float pitch)
{
    return g->rate / (g->p[P_TUNING] * exp2_((pitch - 69.0f) * (1.0f / 12.0f)));
}

/* 12, 19 or 24 semitones: harmonics 2, 3 and 4. TRLC-LINKS: REQ-SND-862 */
static int harmonic(float df)
{
    return absf(df - 12.0f) < 0.5f || absf(df - 19.0f) < 0.5f || absf(df - 24.0f) < 0.5f;
}

/* Counts how many blocks a pitch has stayed. TRLC-LINKS: REQ-SND-860 */
static uint32_t stay(streak *s, float pitch)
{
    if (pitch <= 0.0f) s->blocks = 0u;
    else if (absf(pitch - s->pitch) < 0.4f) s->blocks++;
    else s->blocks = 1u;
    s->pitch = pitch;
    return s->blocks;
}

#endif
