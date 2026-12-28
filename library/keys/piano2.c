/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * Grand Piano 2: a modal model of 88 notes that fills both DSPs. It is the next version of piano.c and stands beside it
 * until the two have been compared by ear; one of them then goes (ADR-SND-TWO-PIANOS).
 *
 * declare name "Grand Piano 2";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "The next version of the grand piano: wider, and it keeps more notes under the pedal; it uses the whole unit. Unfinished: not measured on the unit yet";
 * declare helix_class "keys";
 * declare helix_unfinished "1";
 * declare helix_module "org.openhelix.keys.piano2";
 * declare helix_size "unit";
 * declare events "note_on, note_off, all_off, control";
 * declare tags "piano,acoustic,physical,poly";
 *
 * Every partial of a string is a damped sine (a mode). A struck note starts up to 80 of them, and a
 * second, slower one beside each of the lowest 16: strings of one note exchange energy, so a piano
 * tone falls fast at first and slowly later, with beats (G. Weinreich, JASA 62(6), 1977). Partials lie
 * at k f sqrt(1 + B k^2) (H. Fletcher, JASA 36(1), 1964). A hard hammer is stiffer and leaves the
 * string sooner, so velocity changes the spectrum and not only the level (D. Hall, JASA 79-92; A.
 * Chaigne, A. Askenfelt, JASA 95, 1994). No recording is part of this file: the curves below (stiffness,
 * level and decay over key, frequency and velocity) are regressions over the partials of one grand
 * piano, measured in the Salamander Grand Piano V3 by A. Holm (public domain), and piano-partials.h tells
 * how each single partial differs from them; see docs/third-party.md and ADR-SND-FITTED-PARTIALS. The stiffness of
 * the wound strings follows no curve, so `stiffness` has it as measured for every third key.
 *
 * Two parts: helix_part 0 runs on DSP 1, 1 on DSP 2. Both see the same events in the same order, but not
 * in the same block. So which part plays a note follows from the order of the events alone; which of
 * its voices takes it is each part's own matter. Part 1 adds the strings of part 0 and runs what all
 * strings share: the open strings that resonate with them, the soundboard's knock, the width and the room.
 *
 * More strings can ring under the pedal than a part has voices or time for. A new note then takes the voice that
 * holds the least energy, and where the modes are too many, the voice that loses least gives up its highest ones.
 */
#include <math.h>
#include "block.h"
#include "piano-partials.h"
#include "piano-wound.h"

#ifndef helix_part
#define helix_part 1
#endif

#define STRIKES 64u      /* that can wait */
#define PARTIALS 40u     /* of a stroke that are set up in one block; the lowest notes take two */
#define DAMPERS 4u       /* blocks in which the dampers of all voices follow the keys and the pedal: 3 ms */
#define MODES 96u        /* of one voice: the slow ones first, then the fast ones by frequency */
#define SLOW 16u
/* Cycles per block that a sound which has a DSP to itself may take, large_cycles in
 * crates/soundpack/abi/limits.toml: library/test/inst/test_cost.py compares the two. */
#define CYCLES 234700u
/* What a part runs beside the modes in the dearest block that was found, and what a mode takes with its share of
 * the voice. BUDGET keeps that block SPARE under CYCLES. Its events are the dearest ones together: 16 strikes, 16
 * released keys and a falling pedal, 4 700 cycles. What the strings do in that moment is found and not constructed:
 * the events came again and again to a full piano, every second to fifth block, with the default settings and with
 * random ones. Passages without these events, each setting at both of its ends and a moving pedal found less, but a
 * dearer block may exist. A compiler that makes other code needs both figures again, for each part: measure with
 * BUDGET as it is and with 0.8 and 0.9 of it, and lay a line through the three. Its slope is MODE_CYCLES, its value
 * at no mode OTHER_CYCLES. At half of BUDGET a mode seems to take a third to two thirds less. */
#if helix_part
#define VOICES 24u
#define OTHER_CYCLES 154600u /* resonance, soundboard, width, room */
#define MODE_CYCLES 155u
#else
#define VOICES 44u           /* two of three notes play here, see part_of */
#define OTHER_CYCLES 71000u
#define MODE_CYCLES 151u
#endif
#define SPARE 3000u          /* for the next version of a compiler */
#define BUDGET ((CYCLES - SPARE - OTHER_CYCLES) / MODE_CYCLES) /* modes that may sound at once */
#define LOWEST 21
#define KEYS 88u
#define PEDAL_TOUCH 0.3f /* the pedal's way until it begins to lift the dampers, */
#define PEDAL_DOWN 0.8f  /* and from where on it holds them off the strings */
#define UNDAMPED 90      /* the strings over this note have no dampers */
#define FULL (-4.0f)     /* dB of the whole: four keys at a time are as loud as the other instruments */
#define ONE_FALL 0.5f    /* of a partial over the 16th: from the fast decay to the slow one */
#define HAMMER_ON 0.03f  /* what a sample takes from a string under the hammer that strikes it again: 0.4 of it is left after a block, */
#define STRUCK 0.02f     /* level of a new string at full velocity, until it is taken from the string */
#define TAKEN 0.16f      /* and from one whose voice another note takes */
#define SILENT 1e-10f    /* energy under which a mode is dropped: -100 dB */
#define DB 0.115129255f  /* decibels to an exponent */

enum { P_HAMMER, P_RESONANCE, P_ROOM, P_WIDTH, P_KNOCK, P_LEVEL, P_TOUCH, P_DECAY, P_UNISON, P_STRETCH, P_DAMPER, P_COUNT };

static const blk_param params[P_COUNT] = {
    { 0.0f, 10.0f, 5.0f, 0u },    /* Hammer */
    { 0.0f, 10.0f, 5.0f, 0u },    /* Resonance */
    { 0.0f, 10.0f, 3.0f, 0u },    /* Room */
    { 0.0f, 10.0f, 6.0f, 0u },    /* Width */
    { 0.0f, 10.0f, 5.0f, 0u },    /* Knock */
    { -24.0f, 12.0f, 0.0f, PF_SMOOTH }, /* Level */
    { 0.0f, 10.0f, 5.0f, 0u },    /* Touch */
    { 0.0f, 10.0f, 5.0f, 0u },    /* Decay */
    { 0.0f, 10.0f, 5.0f, 0u },    /* Unison */
    { 0.0f, 10.0f, 5.0f, 0u },    /* Stretch */
    { 20.0f, 1000.0f, 120.0f, 0u } /* Damper */
};

/* A mode: y += d after d = a d - b y. Unlike the usual two-pole recurrence it is in tune in single
 * precision at 27 Hz. a = r^2 and b = (1 - r)^2 + 4 r sin^2(w / 2) for a decay r and a pitch w. */
typedef struct string_voice {
    float y[MODES], d[MODES], a[MODES], b[MODES];
    float own[MODES];    /* the share that a mode loses per sample without a damper */
    float damp;          /* the share that the damper takes from every mode per sample, 0 = off */
    float left, right;   /* gains of the place */
    uint32_t n;          /* modes that still sound */
    float level;         /* what the slow modes hold, for the choice of a voice */
    float edge;          /* what the modes hold that it loses first if there is no room */
    int32_t note;
} string_voice;

/* What both parts know about a key, from the order of events alone */
typedef struct key_state {
    uint32_t held;
    uint32_t home;       /* 1 + the part that plays it, 0 when its damper has fallen */
} key_state;

typedef struct strike {
    int32_t note;
    uint32_t part;
    float vel;
} strike;

#if helix_part
#define HEARING 48u       /* keys, the lowest, whose strings listen with their first four partials; the others with two */
#define HALO (2u * (KEYS + HEARING)) /* first the pairs of partials 1 and 2 of every key, then those of 3 and 4 */
#define BOARD 24u        /* modes of the soundboard and the case that a key's blow excites */
#define LINES 8u
#define SWAYING 4u       /* the last lines of the room, whose lengths move */
#define PASSES 4u        /* all-passes of a chain, */
#define CHAINS 3u        /* one chain for each side and one for the board */
#define SPREADERS 3u     /* all-passes with a delay */
#define SPREAD_WORDS 111u
#define LINE_WORDS 10282u
#define LOW_CUT 0.0327f   /* of the room, 250 Hz: 2 pi f / the rate */
typedef struct surroundings {
    float y[HALO], d[HALO], a[HALO], b[HALO], own[HALO], in[HALO], damp[KEYS];
    float by[BOARD], bd[BOARD], ba[BOARD], bb[BOARD], bg[BOARD];
    float blow, blow_low;             /* noise of the hammer: its level, its filter */
    uint32_t untuned;                 /* so many keys still have the strings of another Stretch */
    uint32_t seed;
    float late[2][DSP_BLOCK];         /* the block that the limiter has seen */
    float line[LINE_WORDS], loss[LINES], low[LINES];
    uint32_t at[LINES];               /* where each line is read and written */
    float sway[SWAYING], swing[SWAYING];   /* how far a line's reading is ahead, and the phase of that */
    float under[2];                   /* what the room does not get */
    float pass[CHAINS][PASSES + 1u][2];
    float before[2];
    float spread[SPREAD_WORDS];
    uint32_t spread_at[SPREADERS];
} surroundings;
#endif

typedef struct piano {
    float p[P_COUNT];
    key_state keys[KEYS];
    strike queue[STRIKES];
    uint32_t first, waiting, last_part, turn;
    uint32_t touched;    /* the hammer of `now` lies on a string that still sounds */
    strike now;          /* the stroke of this part that is being set up, */
    uint32_t now_voice, now_partial;   /* in this voice, from this partial on; 0: none */
    float pedal, gain, limit;
    uint32_t n_modes;
    string_voice v[VOICES];
#if helix_part
    surroundings s;
#endif
} piano;

/* ---- small things ---- */

/* e^x for |x| < 80, error under 2e-5: a set-up needs hundreds of them */
/* TRLC-LINKS: REQ-SND-884 */
static float fast_exp(float x)
{
    union { float f; int32_t i; } s;
    float z = x * 1.44269504f;
    int32_t n = (int32_t)(z + 127.0f) - 127;
    float f = z - (float)n;
    s.i = (n + 127) << 23;
    return s.f * (1.0f + f * (0.693147f + f * (0.240227f + f * (0.0558f + f * (0.00902f + f * 0.0018f)))));
}

/* The same number in -1..1 for the same key and partial: the irregular sides of a real instrument */
/* TRLC-LINKS: REQ-SND-880 */
static float chance(int32_t note, uint32_t k, uint32_t what)
{
    uint32_t h = (uint32_t)note * 73856093u ^ k * 19349663u ^ what * 83492791u;
    h = (h ^ (h >> 13)) * 1274126177u;
    h ^= h >> 16;
    return (float)(int32_t)(h & 0xffffu) * (1.0f / 32768.0f) - 1.0f;
}

/* TRLC-LINKS: REQ-SND-880 */
static float clampf(float x, float lo, float hi)
{
    return x < lo ? lo : (x > hi ? hi : x);
}

/* The place of a note among the keys; the lowest key for a number that none has (a voice that has not
 * played yet), which is never asked for: a check of the arrays goes by it. */
/* TRLC-LINKS: REQ-SND-881 */
static uint32_t key_of(int32_t note)
{
    uint32_t key = (uint32_t)(note - LOWEST);
    return key < KEYS ? key : 0u;
}

/* ---- the instrument's curves, u = (note - 60) / 40 ---- */

/* The wound strings follow no curve: see piano-wound.h. */
/* TRLC-LINKS: REQ-SND-880 */
static float stiffness(int32_t note)
{
    uint32_t key = key_of(note);
    uint32_t i = key / 3u;
    if (i >= 13u) return fast_exp(-8.195f + 0.0894f * (float)(note - 60));
    return wound[i] + (float)(int32_t)(key - 3u * i) * (1.0f / 3.0f) * (wound[i + 1u] - wound[i]);
}

/* The pitch that the string would have without stiffness. Its first partial is the note, with the
 * stretch that tuners give a grand: bass a little flat, treble sharp. */
/* TRLC-LINKS: REQ-SND-870 */
static float pitch(const piano *g, int32_t note)
{
    float n = (float)(note - 62) * 0.025f;
    float cents = 2.4f * g->p[P_STRETCH] * n * n * n;
    return 440.0f * fast_exp(((float)(note - 69) + 0.01f * cents) * 0.0577622650f) / sqrtf(1.0f + stiffness(note));
}

/* Level over frequency for one stroke: a cubic in l = log2(f / 440) / 4, in dB */
typedef struct tone {
    float c0, c1, c2, c3;    /* level */
    float e0, e1, e2;        /* logarithm of the first decay, dB per second */
    float s0, s1, s2;        /* of the second decay */
    float g0, g1, g2;        /* level of the second decay under the first, dB */
} tone;

/* TRLC-LINKS: REQ-SND-872 */
static tone tone_of(const piano *g, int32_t note, float vel)
{
    tone t;
    float u = (float)(note - 60) * 0.025f;
    float v = clampf(vel, 0.2f, 1.0f) - 0.7f;
    float hard = 0.16f * (g->p[P_HAMMER] - 5.0f);
    float slower = 0.14f * (5.0f - g->p[P_DECAY]);
    t.c0 = -22.5f + u * (23.8f + u * (23.3f + 15.1f * u)) + v * (16.0f - 7.6f * v - 0.7f * u);
    if (vel < 0.2f) t.c0 -= (0.2f - vel) * (25.0f + 400.0f * (0.2f - vel));
    if (u > 0.6f) t.c0 += 27.0f * (u - 0.6f);
    if (u < -0.6f) t.c0 += 14.0f * (u + 0.6f);
    t.c1 = -27.6f + u * (-33.3f - 41.0f * u) + v * (15.7f - 0.6f * v) + 12.0f * hard;
    if (u < -0.9f) t.c1 += 120.0f * (-0.9f - u);
    t.c2 = -2.7f + 21.0f * u + 14.8f * v + 6.0f * hard;
    t.c3 = -17.5f;
    t.e0 = 2.95f + u * (1.51f + u * (-0.04f - 0.30f * u)) + slower;
    t.e1 = 0.24f - 0.81f * u;
    t.e2 = 1.11f;
    t.s0 = 1.15f + u * (0.50f + u * (0.40f - 0.14f * u)) + slower;
    if (u > -0.9f && u < 0.9f) t.s0 -= 0.25f * (1.0f - 1.235f * u * u);
    t.s1 = 0.75f + 0.42f * u;
    t.s2 = 0.77f;
    t.g0 = -17.8f + u * (-17.1f + u * (4.6f + 7.2f * u));
    t.g1 = 0.3f + 4.7f * u;
    t.g2 = 1.2f;
    return t;
}

/* ---- the single partials ---- */

/* What sets a partial apart from the curves: levels in dB, decays as logarithms */
typedef struct partial {
    float level, fast, slow, late;
} partial;

/* Byte `at` of a word, signed */
/* TRLC-LINKS: REQ-SND-880 */
static float byte_of(uint32_t w, uint32_t at)
{
    return (float)((int32_t)(w << (24u - 8u * at)) >> 24);
}

/* The partial k of a note, from the recorded key next to it. A key that was not recorded gets a level of its
 * own on top, a partial that could not be measured is drawn by chance. */
/* TRLC-LINKS: REQ-SND-872, REQ-SND-880 */
static partial partial_of(int32_t note, uint32_t k)
{
    uint32_t key = (key_of(note) + 1u) / 3u;
    uint32_t i = measured_at[key] + k - 1u;
    partial p;
    if (i < measured_at[key + 1u] && (measured[i] & 255u) != UNKNOWN) {
        float own = (uint32_t)(note - LOWEST) % 3u != 0u ? 1.2f * chance(note, k, 1u) : 0.0f;
        p.level = 0.25f * byte_of(measured[i], 0u) + own;
        p.fast = 0.025f * byte_of(measured[i], 1u);
        p.slow = 0.025f * byte_of(measured[i], 2u);
        p.late = 0.25f * byte_of(measured[i], 3u);
    } else {
        p.level = (k < 3u ? 3.0f : 8.0f) * chance(note, k, 1u);
        p.fast = 0.4f * chance(note, k, 4u);
        p.slow = 0.0f;
        p.late = 4.0f * chance(note, k, 2u);
    }
    return p;
}

/* ---- strings ---- */

/* The modes of a voice that sound: an even number. The limit is what a check of the arrays goes by. */
/* TRLC-LINKS: REQ-SND-884 */
static uint32_t modes(const string_voice *v)
{
    return v->n < MODES ? v->n : MODES;
}

/* Sets mode i of a voice and adds a stroke of the given height to what it still plays.
 * half = sin(w / 2); fall in dB per second. */
/* TRLC-LINKS: REQ-SND-880 */
static void mode_set(string_voice *v, uint32_t i, float half, float fall, float height)
{
    float x = fall * (DB / DSP_FS_F);
    float r = 1.0f - x + 0.5f * x * x;
    float loss = 1.0f - r;
    v->own[i] = loss;
    v->a[i] = r * r;
    v->b[i] = loss * loss + 4.0f * r * half * half;
    if (i >= v->n) v->y[i] = v->d[i] = 0.0f;
    v->d[i] += height * 2.0f * half * sqrtf(1.0f - half * half);
}

/* The partials of the stroke `now` from the next one on; returns the first that it did not set. The
 * hammer hits an eighth of the way along the string, so every eighth partial is weak. */
/* TRLC-LINKS: REQ-SND-872, REQ-SND-880 */
static uint32_t partials(const piano *g, string_voice *v)
{
    int32_t note = g->now.note;
    const tone t = tone_of(g, note, g->now.vel);
    float f0 = pitch(g, note);
    float stiff = stiffness(note);
    float wide = 0.00012f * g->p[P_UNISON];
    float base = logf(f0 * (1.0f / 440.0f)) * 0.360673760f;   /* log2 / 4 */
    uint32_t end = g->now_partial + PARTIALS;
    uint32_t k;
    if (end > MODES - SLOW + 1u) end = MODES - SLOW + 1u;
    /* 0 means no stroke and never comes here; that the first is 1 is what a check of the arrays goes by */
    for (k = g->now_partial > 0u ? g->now_partial : 1u; k < end; k++) {
        float kk = (float)(int32_t)k;
        float bend = 1.0f + stiff * kk * kk;
        float f = f0 * kk * sqrtf(bend);
        partial own;
        float l, half, s, level, height, late, slow, fast;
        if (f > 15000.0f) break;
        own = partial_of(note, k);
        l = base + logf(kk * kk * bend) * 0.180336880f;
        level = t.c0 + l * (t.c1 + l * (t.c2 + l * t.c3)) + own.level;
        if (level < -97.0f && k > SLOW) break;
        s = sinf(0.376991118f * kk);                          /* pi times 0.12 */
        height = fast_exp(DB * level) * sqrtf(sqrtf(s * s + 0.06f)) * (s < 0.0f ? -1.0f : 1.0f);
        half = sinf(f * (3.14159265f / DSP_FS_F));
        late = 0.0f;
        slow = t.s0 + l * (t.s1 + l * t.s2) + own.slow;
        fast = t.e0 + l * (t.e1 + l * t.e2) + own.fast;
        if (k <= SLOW) {
            late = fast_exp(DB * clampf(t.g0 + l * (t.g1 + l * t.g2) + own.late, -40.0f, -3.0f));
            mode_set(v, k - 1u, half * (1.0f + wide * chance(note, k, 3u)), fast_exp(slow), height * late);
        } else {
            fast += ONE_FALL * (slow - fast);                 /* one mode for both decays */
        }
        mode_set(v, SLOW + k - 1u, half, fast_exp(fast), height * (1.0f - late));
    }
    return k;
}

/* A mode set that a low note leaves empty must not play what lay there before. */
/* TRLC-LINKS: REQ-SND-871 */
static void clear_from(string_voice *v, uint32_t i, uint32_t end)
{
    for (; i < end; i++) v->y[i] = v->d[i] = v->a[i] = v->b[i] = v->own[i] = 0.0f;
}

/* What changes for every mode of a string when its damper takes another share per sample */
typedef struct damping {
    float was, now;
    float ratio, back;   /* of what is left after a sample, now to before, and its reciprocal */
} damping;

/* TRLC-LINKS: REQ-SND-876, REQ-SND-881 */
static damping damping_of(float was, float now)
{
    damping c = { was, now, (1.0f - now) / (1.0f - was), (1.0f - was) / (1.0f - now) };
    return c;
}

/* Another damper on mode i, which loses `own` of itself per sample without one. What the pitch gives to b stays, and a
 * comes from the losses alone: they are small, and by the rounding of factors multiplied again and again a bass
 * string would leave its pitch once a pedal has moved some hundred times. The step d of the new decay
 * leads to the same y one sample ago but for the ratio, or a slow swing would grow with every change. */
/* TRLC-LINKS: REQ-SND-876, REQ-SND-881 */
static void mode_damp(const float *restrict y, float *restrict d, float *restrict a, float *restrict b, float own, const damping *c)
{
    float old = own + c->was * (1.0f - own);
    float loss = own + c->now * (1.0f - own);
    *b = loss * loss + c->ratio * (*b - old * old);
    *a = (1.0f - loss) * (1.0f - loss);
    *d = *y - (*y - *d) * c->back;
}

/* The damper touches the string or leaves it. */
/* TRLC-LINKS: REQ-SND-876, REQ-SND-881 */
static void string_damp(string_voice *v, float damp)
{
    const damping change = damping_of(v->damp, damp);
    const uint32_t n = modes(v);
    uint32_t i;
    if (damp == v->damp) return;
    v->damp = damp;
    for (i = 0u; i < n; i++) mode_damp(&v->y[i], &v->d[i], &v->a[i], &v->b[i], v->own[i], &change);
}

/* The hammer hits: the place and the level of the string, and a string of another note starts at rest. */
/* TRLC-LINKS: REQ-SND-880 */
static void string_strike(const piano *g, string_voice *v)
{
    int32_t note = g->now.note;
    /* `strings_run` moves the fundamental to the left too; over the bass it is most of the sound */
    float place = clampf((float)(note - 44) * 0.007f, 0.0f, 0.25f) * 0.1f * g->p[P_WIDTH];
    if (v->note != note) v->n = 0u;
    v->note = note;
    string_damp(v, 0.0f);
    v->level = v->edge = STRUCK * fast_exp(DB * 70.0f * (g->now.vel - 1.0f));
    v->left = sqrtf(0.5f - place);
    v->right = sqrtf(0.5f + place);
}

/* A block's share of the set-up. Until the last one the string keeps the high partials that it had. */
/* TRLC-LINKS: REQ-SND-880, REQ-SND-884 */
static void string_set(piano *g, string_voice *v)
{
    uint32_t from = g->now_partial;
    uint32_t k = partials(g, v);
    uint32_t n = SLOW + k - 1u;
    if (k == from + PARTIALS && k <= MODES - SLOW) {
        g->now_partial = k;
        if (v->n < n) v->n = n;
        return;
    }
    g->now_partial = 0u;
    if (n < 2u * SLOW) clear_from(v, n - SLOW, SLOW);
    if ((n & 1u) != 0u && n < MODES) clear_from(v, n, n + 1u);
    v->n = (n + 1u) & ~1u;
}

/* One block of a voice: even modes into e, odd ones into o. */
/* TRLC-LINKS: REQ-SND-884 */
static void string_run(string_voice *v, float *restrict e, float *restrict o)
{
    const uint32_t n = modes(v);
    uint32_t i;
    uint32_t t;
    for (i = 0u; i + 1u < n; i += 2u) {
        float y = v->y[i], d = v->d[i], y2 = v->y[i + 1u], d2 = v->d[i + 1u];
        const float a = v->a[i], b = v->b[i], a2 = v->a[i + 1u], b2 = v->b[i + 1u];
        for (t = 0u; t < DSP_BLOCK; t++) {
            d = a * d - b * y;
            d2 = a2 * d2 - b2 * y2;
            y += d;
            y2 += d2;
            e[t] += y;
            o[t] += y2;
        }
        v->y[i] = y;
        v->d[i] = d;
        v->y[i + 1u] = y2;
        v->d[i + 1u] = d2;
    }
}

/* Drops the highest modes once they are silent. */
/* TRLC-LINKS: REQ-SND-884 */
static void string_trim(string_voice *v)
{
    uint32_t i = modes(v);
    while (i > 1u) {
        i -= 2u;
        float e = v->y[i] * v->y[i] + v->y[i + 1u] * v->y[i + 1u];
        float k = v->d[i] * v->d[i] + v->d[i + 1u] * v->d[i + 1u];
        if (e > SILENT || k > SILENT * (v->b[i] + v->b[i + 1u])) return;
        v->n = i;
    }
}

/* What modes hold: the square of the radius of each turn */
/* TRLC-LINKS: REQ-SND-884 */
static float held_by(const string_voice *v, uint32_t from, uint32_t to)
{
    float sum = 0.0f;
    uint32_t i;
    for (i = from; i < to && i < MODES; i++) sum += v->y[i] * v->y[i] + v->d[i] * v->d[i] / v->b[i];
    return sum;
}

/* How many modes a voice keeps that has to make room */
/* TRLC-LINKS: REQ-SND-884 */
static uint32_t kept(uint32_t n) { return n > 2u * SLOW ? n / 4u * 2u : n / 2u & ~1u; }

/* Taken from the string itself, since the notes of the treble end 20 times as fast as those of the bass and a
 * second decay follows the first. */
/* TRLC-LINKS: REQ-SND-884 */
static void level_take(string_voice *v)
{
    const uint32_t n = modes(v);
    v->level = held_by(v, 0u, n < SLOW ? n : SLOW);
    v->edge = held_by(v, kept(n), n);
}

/* TRLC-LINKS: REQ-SND-881 */
static int is_open(const piano *g, int32_t note)
{
    return g->keys[key_of(note)].held != 0u || g->pedal >= PEDAL_DOWN || note >= UNDAMPED;
}

/* The same for a voice of this part. When the other part has taken the note over, the rest here stays damped. */
/* TRLC-LINKS: REQ-SND-881, REQ-SND-882 */
static int is_voice_open(const piano *g, int32_t note)
{
    return is_open(g, note) && g->keys[key_of(note)].home != 2u - helix_part;
}

/* What the damper takes per sample; bass strings are heavier. Between its two ends the pedal lets a string
 * ring up to a hundred times as long, as evenly as one hears it: the half pedal. */
/* TRLC-LINKS: REQ-SND-881 */
static float damper(const piano *g, int32_t note, int open)
{
    float lift = clampf((g->pedal - PEDAL_TOUCH) / (PEDAL_DOWN - PEDAL_TOUCH), 0.0f, 1.0f);
    float ms;
    if (open) return 0.0f;
    ms = g->p[P_DAMPER] * fast_exp((float)(60 - note) * 0.028f + 4.6f * lift);
    return 6.9078f / (ms * 0.001f * DSP_FS_F);
}

/* The part of a new note: the one that the key had while its string was free, else in turn. Part 0 has
 * room for twice as many modes as part 1, so it gets two notes of three. */
/* TRLC-LINKS: REQ-SND-882 */
static uint32_t part_of(piano *g, key_state *k)
{
    if (k->home == 0u) {
        g->last_part = (g->last_part + 1u) % 3u;
        k->home = 1u + (g->last_part & 1u);
    }
    return k->home - 1u;
}

/* TRLC-LINKS: REQ-SND-882 */
static void note_on(piano *g, int32_t note, float vel)
{
    key_state *k = &g->keys[key_of(note)];
    strike *q = &g->queue[(g->first + g->waiting) % STRIKES];
    uint32_t part = part_of(g, k);
    k->held = 1u;
    if (g->waiting == STRIKES) return;
    q->note = note;
    q->part = part;
    q->vel = clampf(vel + 0.16f * (g->p[P_TOUCH] - 5.0f) * vel * (1.0f - vel), 0.01f, 1.0f);
    g->waiting++;
}

/* A damper that has fallen frees its key for the other part. */
/* TRLC-LINKS: REQ-SND-882 */
static void home_clear(piano *g, int32_t note)
{
    if (is_open(g, note) == 0) g->keys[key_of(note)].home = 0u;
}

/* TRLC-LINKS: REQ-SND-882 */
static void homes_clear(piano *g)
{
    uint32_t i;
    if (g->pedal >= PEDAL_DOWN) return;
    for (i = 0u; i < UNDAMPED - LOWEST; i++) {
        if (g->keys[i].held == 0u) g->keys[i].home = 0u;
    }
}

/* The voice of this part for a note: its own if it still sounds, else the one that should be quietest. The lowest
 * note that a finger or the pedal holds keeps its voice, however soft: what lies over it leans on it. */
/* TRLC-LINKS: REQ-SND-884 */
static uint32_t find_voice(const piano *g, int32_t note)
{
    uint32_t i;
    uint32_t best;
    uint32_t bass = VOICES;
    for (i = 0u; i < VOICES; i++) {
        const string_voice *v = &g->v[i];
        if (v->note == note) return i;
        if (v->level > 0.0f && is_voice_open(g, v->note)
            && (bass == VOICES || v->note < g->v[bass].note)) bass = i;
    }
    best = bass == 0u ? 1u : 0u;
    for (i = 0u; i < VOICES; i++) {
        if (i != bass && g->v[i].level < g->v[best].level) best = i;
    }
    return best;
}

/* Makes room in the time of a block: the voices that lose least by it lose their highest modes. */
/* TRLC-LINKS: REQ-SND-884 */
static void shed(piano *g, uint32_t keep)
{
    uint32_t i;
    uint32_t round;
    for (round = 0u; g->n_modes > BUDGET && round < 8u; round++) {
        uint32_t worst = keep == 0u ? 1u : 0u;
        for (i = 0u; i < VOICES; i++) {
            if (i != keep && g->v[i].n > SLOW
                && (g->v[worst].n <= SLOW || g->v[i].edge < g->v[worst].edge)) worst = i;
        }
        i = kept(g->v[worst].n);
        g->n_modes -= g->v[worst].n - i;
        g->v[worst].n = i;
        g->v[worst].edge *= 4.0f;       /* a guess until it is taken again: the lower half holds more */
    }
}

#if helix_part
/* ---- what the strings share ---- */

/* Where each line begins and ends; the lengths are primes. */
static const uint32_t line_start[LINES] = { 0u, 743u, 1630u, 2663u, 3844u, 5171u, 6658u, 8351u };
static const uint32_t line_end[LINES] = { 743u, 1630u, 2663u, 3844u, 5171u, 6658u, 8351u, LINE_WORDS };

/* A mode of the soundboard or a listening string: coefficients for a pitch and a loss per sample */
/* TRLC-LINKS: REQ-SND-883 */
static void listener(float *a, float *b, float *in, float f, float loss)
{
    float half = sinf(f * (3.14159265f / DSP_FS_F));
    float r = 1.0f - loss;
    *a = r * r;
    *b = loss * loss + 4.0f * r * half * half;
    *in = 4.0f * half * loss;
}

/* TRLC-LINKS: REQ-SND-883 */
static uint32_t first_of(uint32_t pair)
{
    return pair < KEYS + HEARING ? 2u * pair : 0u;
}

/* A pair of listeners: partial k of a string and the next one */
/* TRLC-LINKS: REQ-SND-883 */
static void listen(const piano *g, surroundings *s, uint32_t pair, int32_t note, float k)
{
    float t = 9.0f * fast_exp((float)(60 - note) * 0.03f);
    uint32_t j;
    for (j = 0u; j < 2u; j++) {
        uint32_t i = first_of(pair) + j;
        float f = pitch(g, note) * k * sqrtf(1.0f + stiffness(note) * k * k);
        s->own[i] = 6.9078f / (t * DSP_FS_F) * (1.0f + 0.65f * (k - 1.0f));
        listener(&s->a[i], &s->b[i], &s->in[i], f, s->own[i]);
        k += 1.0f;
    }
}

/* The strings of a key are tuned, and free of their damper. TRLC-LINKS: REQ-SND-883 */
static void key_tune(piano *g, uint32_t key)
{
    int32_t note = (int32_t)key + LOWEST;
    listen(g, &g->s, key, note, 1.0f);
    if (key < HEARING) listen(g, &g->s, KEYS + key, note, 3.0f);
    g->s.damp[key] = 0.0f;
}

/* TRLC-LINKS: REQ-SND-883 */
static void surroundings_init(piano *g)
{
    surroundings *s = &g->s;
    uint32_t i;
    for (i = 0u; i < KEYS; i++) key_tune(g, i);
    for (i = 0u; i < BOARD; i++) {
        float x = (float)(int32_t)i;
        float f = 52.0f * fast_exp(0.17f * x) * (1.0f + 0.05f * chance(7, i, 5u));
        listener(&s->ba[i], &s->bb[i], &s->bg[i], f, 6.9078f / ((0.27f + 40.0f / f) * DSP_FS_F));
        s->bg[i] = 2.0f * 3.14159265f * f / DSP_FS_F * (chance(9, i, 6u) > 0.0f ? 1.0f : -1.0f) / (1.0f + 0.05f * x);
    }
    s->seed = 1u;
    for (i = 0u; i < LINES; i++) s->at[i] = line_start[i];
}

/* TRLC-LINKS: REQ-SND-883 */
static void room_set(piano *g)
{
    float t60 = 0.35f + 0.22f * g->p[P_ROOM];
    uint32_t i;
    for (i = 0u; i < LINES; i++) {
        g->s.loss[i] = fast_exp(-6.9078f * (float)(int32_t)(line_end[i] - line_start[i]) / (DSP_FS_F * t60));
    }
}

/* The blow of the hammer and the key on the frame: it is most of what one hears of the top notes */
/* TRLC-LINKS: REQ-SND-883 */
static void knock(piano *g, int32_t note, float vel)
{
    surroundings *s = &g->s;
    float h = 0.0023f * g->p[P_KNOCK] * vel * sqrtf(vel) * fast_exp((float)(note < 84 ? note - 60 : 108 - note) * 0.042f);
    float x = clampf((float)(note - 60) * 0.025f, 0.0f, 1.0f);
    float high = x * (2.0f - x);
    float brighter = fast_exp(0.118f * high);                 /* from one mode to the next */
    float w = h * fast_exp(-1.2f * high);
    uint32_t i;
    for (i = 0u; i < BOARD; i++) {
        s->bd[i] += w * s->bg[i] * (1.0f + 0.4f * chance(note, i, 7u));
        w *= brighter;
    }
    s->blow += (5.0f - 2.2f * high) * h * vel;
}

/* The open strings ring with the others: those of held keys, or all of them with the pedal down */
/* TRLC-LINKS: REQ-SND-883 */
static void halo_run(piano *g, const float *restrict x, float *restrict e, float *restrict o)
{
    surroundings *s = &g->s;
    uint32_t i;
    uint32_t t;
    float wet = 0.03f * g->p[P_RESONANCE];
    for (i = 0u; i < HALO; i += 2u) {
        float y = s->y[i], d = s->d[i], y2 = s->y[i + 1u], d2 = s->d[i + 1u];
        const float a = s->a[i], b = s->b[i], a2 = s->a[i + 1u], b2 = s->b[i + 1u];
        const float in = s->in[i] * wet, in2 = s->in[i + 1u] * wet;
        for (t = 0u; t < DSP_BLOCK; t++) {
            d = a * d - b * y + in * x[t];
            d2 = a2 * d2 - b2 * y2 + in2 * x[t];
            y += d;
            y2 += d2;
            e[t] += y;
            o[t] += y2;
        }
        s->y[i] = y;
        s->d[i] = d;
        s->y[i + 1u] = y2;
        s->d[i + 1u] = d2;
    }
}

/* TRLC-LINKS: REQ-SND-881, REQ-SND-883 */
static void pair_damp(surroundings *s, uint32_t pair, const damping *c)
{
    uint32_t i = first_of(pair);
    mode_damp(&s->y[i], &s->d[i], &s->a[i], &s->b[i], s->own[i], c);
    mode_damp(&s->y[i + 1u], &s->d[i + 1u], &s->a[i + 1u], &s->b[i + 1u], s->own[i + 1u], c);
}

/* TRLC-LINKS: REQ-SND-881, REQ-SND-883 */
static void halo_damp(surroundings *s, uint32_t key, float damp)
{
    const damping change = damping_of(s->damp[key], damp);
    if (damp == s->damp[key]) return;
    s->damp[key] = damp;
    pair_damp(s, key, &change);
    if (key < HEARING) pair_damp(s, KEYS + key, &change);
}

/* Key by key, eight a block: which of the listening strings are free */
/* TRLC-LINKS: REQ-SND-881 */
static void halo_update(piano *g)
{
    uint32_t j;
    for (j = 0u; j < 8u; j++) {
        uint32_t key = (g->turn * 8u + j) % KEYS;
        halo_damp(&g->s, key, damper(g, (int32_t)key + LOWEST, is_open(g, (int32_t)key + LOWEST)));
    }
}

/* Stretch was turned: one key a block follows, while there is time for it. TRLC-LINKS: REQ-SND-883, REQ-SND-884 */
static void halo_tune(piano *g)
{
    uint32_t key = g->s.untuned - 1u;
    if (key >= KEYS || g->n_modes > BUDGET / 2u) return;    /* none is left, or there is no time */
    key_tune(g, key);
    halo_damp(&g->s, key, damper(g, (int32_t)key + LOWEST, is_open(g, (int32_t)key + LOWEST)));
    g->s.untuned = key;
}

/* TRLC-LINKS: REQ-SND-883 */
static void board_run(surroundings *s, float *restrict e, float *restrict o)
{
    uint32_t i;
    uint32_t t;
    for (i = 0u; i < BOARD; i += 2u) {
        float y = s->by[i], d = s->bd[i], y2 = s->by[i + 1u], d2 = s->bd[i + 1u];
        const float a = s->ba[i], b = s->bb[i], a2 = s->ba[i + 1u], b2 = s->bb[i + 1u];
        for (t = 0u; t < DSP_BLOCK; t++) {
            d = a * d - b * y;
            d2 = a2 * d2 - b2 * y2;
            y += d;
            y2 += d2;
            e[t] += y;
            o[t] += y2;
        }
        s->by[i] = y;
        s->bd[i] = d;
        s->by[i + 1u] = y2;
        s->bd[i + 1u] = d2;
    }
    for (t = 0u; t < DSP_BLOCK; t++) {
        float w;
        s->seed = s->seed * 1103515245u + 12345u;
        w = (float)(int32_t)s->seed * 4.656612875e-10f * s->blow;
        s->blow *= 0.9982f;                                   /* silent after 80 ms */
        s->blow_low += 0.28f * (w - s->blow_low);
        e[t] += s->blow_low;
        o[t] += 0.6f * s->blow_low;
    }
}

/* A chain of all-passes. Over the whole range of hearing, the two chains of `turned_by` give waves that stand a
 * quarter of a turn apart, when the first one comes a sample late (coefficients: O. Niemitalo, "Polyphase IIR Hilbert
 * transformers", public domain). */
static const float turned_by[2][PASSES] = {
    { 0.479400867f, 0.876218491f, 0.976597458f, 0.997499256f },
    { 0.161758497f, 0.733028943f, 0.945349700f, 0.990599156f },
};

/* TRLC-LINKS: REQ-SND-880 */
static void chain_run(float (*restrict old)[2], const float *restrict c, float *restrict x)
{
    uint32_t i;
    uint32_t t;
    for (i = 0u; i < PASSES; i++) {
        float x1 = old[i][0], x2 = old[i][1], y1 = old[i + 1u][0], y2 = old[i + 1u][1];
        const float a = c[i];
        for (t = 0u; t < DSP_BLOCK; t++) {
            float y = a * (x[t] + y2) - x2;
            x2 = x1;
            x1 = x[t];
            y2 = y1;
            y1 = y;
            x[t] = y;
        }
        old[i][0] = x1;
        old[i][1] = x2;
        if (i + 1u == PASSES) {
            old[PASSES][0] = y1;
            old[PASSES][1] = y2;
        }
    }
}

/* All-passes with delays of up to 1.4 ms: over some 600 Hz every partial leaves them with a phase of its own. */
/* TRLC-LINKS: REQ-SND-880 */
static void spreaders_run(surroundings *s, float *restrict x)
{
    static const uint32_t from[SPREADERS] = { 0u, 13u, 44u };
    static const uint32_t length[SPREADERS] = { 13u, 31u, 67u };
    uint32_t i;
    uint32_t t;
    for (i = 0u; i < SPREADERS; i++) {
        uint32_t at = s->spread_at[i] < length[i] ? s->spread_at[i] : 0u;
        for (t = 0u; t < DSP_BLOCK; t++) {
            uint32_t place = from[i] + at;
            float *cell = &s->spread[place < SPREAD_WORDS ? place : 0u];
            float old = *cell;
            float in = x[t] - 0.5f * old;
            *cell = in;
            x[t] = old + 0.5f * in;
            at = at + 1u < length[i] ? at + 1u : 0u;
        }
        s->spread_at[i] = at;
    }
}

/* The width of the instrument. A board radiates every partial to each side with a phase of its own, so the ears
 * get two different sounds with the same partials. Here the board's part goes to one side as it is and to the other
 * one upside down: apart it opens the picture, and together it cancels. */
/* TRLC-LINKS: REQ-SND-880 */
static void width_run(piano *g, float *restrict l, float *restrict r)
{
    surroundings *s = &g->s;
    float wide = 0.1f * g->p[P_WIDTH];
    float gain = 1.0f / sqrtf(1.0f + wide * wide);
    float x[DSP_BLOCK];
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) x[t] = 0.5f * (l[t] + r[t]);
    chain_run(s->pass[0], turned_by[0], l);
    chain_run(s->pass[1], turned_by[0], r);
    chain_run(s->pass[2], turned_by[1], x);
    spreaders_run(s, x);
    for (t = 0u; t < DSP_BLOCK; t++) {
        float a = s->before[0], b = s->before[1];
        s->before[0] = l[t];
        s->before[1] = r[t];
        l[t] = gain * (a + wide * x[t]);
        r[t] = gain * (b - wide * x[t]);
    }
}

/* TRLC-LINKS: REQ-SND-883 */
static void lines_step(uint32_t *at)
{
    uint32_t i;
    for (i = 0u; i < LINES; i++) {
        uint32_t next = at[i] + 1u;
        at[i] = next < line_end[i] ? next : line_start[i];
    }
}

/* How far ahead of its end each of the last lines is read by the end of this block: up to 28 samples, there and back
 * in one to three seconds. A line that stands still rings at some notes and is silent at the ones beside them. */
/* TRLC-LINKS: REQ-SND-883 */
static void lines_sway(surroundings *s, float *step)
{
    static const float pace[SWAYING] = { 0.31f, 0.47f, 0.67f, 0.89f };   /* per second */
    uint32_t i;
    for (i = 0u; i < SWAYING; i++) {
        s->swing[i] += pace[i] * (6.28318531f * DSP_BLOCK / DSP_FS_F);
        if (s->swing[i] > 6.28318531f) s->swing[i] -= 6.28318531f;
        step[i] = (14.0f + 14.0f * sinf(s->swing[i]) - s->sway[i]) * (1.0f / DSP_BLOCK);
    }
}

/* Where line i is read and written */
/* TRLC-LINKS: REQ-SND-883 */
static float *line_at(surroundings *s, uint32_t i)
{
    uint32_t at = s->at[i];
    return &s->line[at < LINE_WORDS ? at : 0u];
}

/* A line, read `ahead` samples before its end */
/* TRLC-LINKS: REQ-SND-883 */
static float line_read(const surroundings *s, uint32_t i, float ahead)
{
    uint32_t whole = (uint32_t)(int32_t)ahead;
    uint32_t a = s->at[i] + whole;
    uint32_t b;
    if (a >= line_end[i]) a -= line_end[i] - line_start[i];
    b = a + 1u < line_end[i] ? a + 1u : line_start[i];
    if (a >= LINE_WORDS || b >= LINE_WORDS) return 0.0f;
    return s->line[a] + (ahead - (float)(int32_t)whole) * (s->line[b] - s->line[a]);
}

/* Eight delay lines that feed each other through a Householder matrix (J.-M. Jot, A. Chaigne, AES 90,
 * 1991): the wood's fast diffusion and the room. The lowest octaves stay out of it, where so few lines have
 * resonances that lie apart. */
/* TRLC-LINKS: REQ-SND-883 */
static void room_run(piano *g, float *restrict l, float *restrict r)
{
    surroundings *s = &g->s;
    const float wet = 0.022f * g->p[P_ROOM];
    float step[SWAYING];
    uint32_t t;
    uint32_t i;
    lines_sway(s, step);
    for (t = 0u; t < DSP_BLOCK; t++) {
        float x[LINES], in[2];
        float sum = 0.0f;
        s->under[0] += LOW_CUT * (l[t] - s->under[0]);
        s->under[1] += LOW_CUT * (r[t] - s->under[1]);
        in[0] = l[t] - s->under[0];
        in[1] = r[t] - s->under[1];
        for (i = 0u; i < LINES - SWAYING; i++) x[i] = *line_at(s, i);
        for (i = 0u; i < SWAYING; i++) {
            s->sway[i] += step[i];
            x[LINES - SWAYING + i] = line_read(s, LINES - SWAYING + i, s->sway[i]);
        }
        for (i = 0u; i < LINES; i++) sum += x[i];
        sum *= 0.25f;
        for (i = 0u; i < LINES; i++) {
            float w = in[i & 1u] + (x[i] - sum) * s->loss[i];
            s->low[i] += 0.72f * (w - s->low[i]);
            *line_at(s, i) = s->low[i];
        }
        lines_step(s->at);
        l[t] += wet * (x[0] - x[2] + x[4] - x[6]);
        r[t] += wet * (x[1] - x[3] + x[5] - x[7]);
    }
}

/* The loudest sample of a block. TRLC-LINKS: REQ-SND-880 */
static float loudest(const float *restrict l, const float *restrict r)
{
    float peak = 0.0f;
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        float a = fabsf(l[t]);
        float b = fabsf(r[t]);
        if (a > peak) peak = a;
        if (b > peak) peak = b;
    }
    return peak;
}

/* The level, and a limiter for the heaviest chords: it holds the loudest sample of a block under 0.95
 * and lets go over a second. The sound leaves a block late, so that the gain is down when a peak comes. */
/* TRLC-LINKS: REQ-SND-880 */
static void level_run(piano *g, float *restrict l, float *restrict r)
{
    float level = fast_exp(DB * (g->p[P_LEVEL] + FULL));
    float peak = level * loudest(l, r);
    float gain = g->gain;
    float step;
    uint32_t t;
    g->limit += 0.0007f * (1.0f - g->limit);
    if (peak * g->limit > 0.95f) g->limit = 0.95f / peak;
    step = (level * g->limit - gain) * (1.0f / DSP_BLOCK);
    for (t = 0u; t < DSP_BLOCK; t++) {
        float a = g->s.late[0][t];
        float b = g->s.late[1][t];
        g->s.late[0][t] = l[t];
        g->s.late[1][t] = r[t];
        l[t] = clampf(a * gain, -1.0f, 1.0f);
        r[t] = clampf(b * gain, -1.0f, 1.0f);
        gain += step;
    }
    g->gain = gain;
}

/* TRLC-LINKS: REQ-SND-883 */
static void surroundings_run(piano *g, float *const *in, float *l, float *r)
{
    float mono[DSP_BLOCK];
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        l[t] += in[0][t];
        r[t] += in[1][t];
        mono[t] = l[t] + r[t];
    }
    halo_update(g);
    halo_tune(g);
    halo_run(g, mono, l, r);
    board_run(&g->s, l, r);
    width_run(g, l, r);
    room_run(g, l, r);
    level_run(g, l, r);
}
#endif

/* ---- the module ---- */

/* Takes the oldest waiting stroke. One of this part finds its voice; if that still sounds, the hammer first lies on
 * the string for a block, since to cut what it plays would be a click. */
/* TRLC-LINKS: REQ-SND-884, REQ-SND-882 */
static void next_strike(piano *g)
{
    const strike q = g->queue[g->first];
    if (g->waiting == 0u) return;
    g->first = (g->first + 1u) % STRIKES;
    g->waiting--;
    if (q.part == helix_part) {
        string_voice *v;
        g->now = q;
        g->now_voice = find_voice(g, q.note);
        g->now_partial = 1u;
        v = &g->v[g->now_voice];
        g->touched = v->n;
        string_damp(v, v->note == q.note ? HAMMER_ON : TAKEN);
    }
#if helix_part
    knock(g, q.note, q.vel);
#endif
}

/* The hammer leaves the string of `now`. */
/* TRLC-LINKS: REQ-SND-884 */
static void hammer_off(piano *g)
{
    string_voice *v = &g->v[g->now_voice];
    g->touched = 0u;
    g->n_modes -= v->n;
    string_strike(g, v);
    g->n_modes += v->n;
}

/* The set-up of a voice takes a good part of a block, so there is a share of one per block. The parts
 * work side by side: a chord of ten notes is spread over 7 ms at most, less than ten fingers do. */
/* TRLC-LINKS: REQ-SND-884 */
static void strikes_run(piano *g)
{
    string_voice *v;
    if (g->touched != 0u) {
        hammer_off(g);
    } else if (g->now_partial == 0u) {
        next_strike(g);
        if (g->now_partial == 0u) next_strike(g);  /* the first one was for the other part */
        if (g->now_partial == 0u || g->touched != 0u) return;
        hammer_off(g);
    }
    v = &g->v[g->now_voice];
    g->n_modes -= v->n;
    string_set(g, v);
    g->n_modes += v->n;
    shed(g, g->now_voice);
}

/* Whether the hammer is on the string of a voice, or its partials are being set. A damper has to wait: it would
 * change some of the partials and not the others, and lifted again it would make these grow without end. */
/* TRLC-LINKS: REQ-SND-881, REQ-SND-884 */
static int is_being_set(const piano *g, uint32_t voice)
{
    return voice == g->now_voice && (g->touched != 0u || g->now_partial != 0u);
}

/* TRLC-LINKS: REQ-SND-884, REQ-SND-881 */
static void strings_run(piano *g, float *l, float *r)
{
    float side = 0.01f * g->p[P_WIDTH];    /* the board throws even and odd partials to other sides */
    uint32_t i;
    uint32_t t;
    string_voice *turn = &g->v[g->turn % VOICES];
    g->n_modes -= turn->n;
    string_trim(turn);
    if (turn != &g->v[g->now_voice] || g->now_partial == 0u) level_take(turn);
    g->n_modes += turn->n;
    for (i = 0u; i < VOICES; i++) {
        string_voice *v = &g->v[i];
        float e[DSP_BLOCK] = { 0.0f };
        float o[DSP_BLOCK] = { 0.0f };
        if (v->n == 0u) continue;
        if ((g->turn + i) % DAMPERS == 0u && is_being_set(g, i) == 0) string_damp(v, damper(g, v->note, is_voice_open(g, v->note)));
        string_run(v, e, o);
        for (t = 0u; t < DSP_BLOCK; t++) {
            float all = e[t] + o[t];
            float apart = side * (e[t] - o[t]);
            l[t] += v->left * all + apart;
            r[t] += v->right * all - apart;
        }
    }
}

/* TRLC-LINKS: REQ-SND-880 */
static void process(void *st, float *const *in, float *const *out, uint32_t n)
{
    piano *g = st;
    float *l = out[0];
    float *r = out[1];
    uint32_t t;
    for (t = 0u; t < n; t++) l[t] = r[t] = 0.0f;
    strikes_run(g);
    strings_run(g, l, r);
#if helix_part
    surroundings_run(g, in, l, r);
#else
    (void)in;
#endif
    g->turn++;
}

/* As in every instrument: the pedal comes up too, and no stroke that waits is played.
 * TRLC-LINKS: REQ-SND-881, REQ-SND-882 */
static void all_off(piano *g)
{
    uint32_t i;
    g->waiting = 0u;
    g->pedal = 0.0f;
    for (i = 0u; i < KEYS; i++) g->keys[i].held = 0u;
    homes_clear(g);
}

/* A key goes down or up: number and velocity, 0 of which is up. */
/* TRLC-LINKS: REQ-SND-881, REQ-SND-882 */
static void key_event(piano *g, uint32_t note, float vel)
{
    if (note < LOWEST || note >= LOWEST + KEYS) return;
    if (vel > 0.0f) {
        note_on(g, (int32_t)note, vel);
        return;
    }
    g->keys[key_of((int32_t)note)].held = 0u;
    home_clear(g, (int32_t)note);
}

/* TRLC-LINKS: REQ-SND-881 */
static void pedal_event(piano *g, float v)
{
    int falls = g->pedal >= PEDAL_DOWN && v < PEDAL_DOWN;
    g->pedal = v;
    if (falls) homes_clear(g);
}

/* TRLC-LINKS: REQ-SND-881, REQ-SND-882 */
static void event(void *st, uint32_t kind, const uint32_t *a, uint32_t n)
{
    piano *g = st;
    union { uint32_t u; float f; } x;
    if (kind == EV_ALL_OFF) all_off(g);
    if (n == 0u) return;
    if (kind == EV_NOTE_OFF) key_event(g, a[0], 0.0f);
    if (n < 2u) return;
    x.u = a[1];
    if (kind == EV_NOTE_ON) key_event(g, a[0], x.f);
    if (kind == EV_CONTROL && a[0] == CTL_SUSTAIN) pedal_event(g, x.f);
}

/* TRLC-LINKS: REQ-SND-880 */
static void param(void *st, uint32_t idx, float v)
{
    piano *g = st;
    g->p[idx] = v;
#if helix_part
    if (idx == P_ROOM) room_set(g);
    if (idx == P_STRETCH) g->s.untuned = KEYS;
#endif
}

/* TRLC-LINKS: REQ-SND-871 */
static void reset(void *st)
{
    piano *g = st;
    uint32_t i;
    for (i = 0u; i < KEYS; i++) g->keys[i].held = g->keys[i].home = 0u;
    for (i = 0u; i < VOICES; i++) {
        g->v[i].n = 0u;
        g->v[i].note = 0;
        g->v[i].damp = 0.0f;
        g->v[i].level = 0.0f;
    }
    g->last_part = 0u;
    g->n_modes = g->waiting = g->now_partial = g->touched = 0u;
    g->pedal = 0.0f;
#if helix_part
    mem_zero(g->s.y, HALO);
    mem_zero(g->s.d, HALO);
    mem_zero(g->s.by, BOARD);
    mem_zero(g->s.bd, BOARD);
    mem_zero(g->s.line, LINE_WORDS);
    mem_zero(g->s.late, 2u * DSP_BLOCK);
    mem_zero(g->s.pass, 2u * CHAINS * (PASSES + 1u));
    mem_zero(g->s.spread, SPREAD_WORDS);
    g->s.before[0] = g->s.before[1] = g->s.under[0] = g->s.under[1] = 0.0f;
    g->s.blow = g->s.blow_low = 0.0f;
#endif
}

/* TRLC-LINKS: REQ-SND-880 */
static int init(void *st)
{
    piano *g = st;
    uint32_t i;
    for (i = 0u; i < P_COUNT; i++) g->p[i] = params[i].def;
    g->gain = g->limit = 1.0f;
#if helix_part
    surroundings_init(g);
    room_set(g);
#endif
    reset(st);
    return 1;
}

const blk_class module_class = {
    .n_in = 2u * helix_part,
    .n_out = 2u,
    .n_params = P_COUNT,
    .params = params,
    .state_size = sizeof(piano),
    .init = init,
    .param = param,
    .process = process,
    .event = event,
    .reset = reset,
};
