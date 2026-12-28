/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * The drums that the kits are made of, for kit.h: numbers alone, no measured instrument among them. Skins
 * have the modes of a membrane with an air load, bars and plates those of their kind; the many modes of the
 * plates are spread by chance at the density of a cymbal's. */
#ifndef DRUMS_H
#define DRUMS_H

#include "block.h"

/* The pages of controls, and the drums that they belong to */
enum { KICK, SNARE, STICK, CLAP, HAT, TOM, CRASH, RIDE, PERC, GROUPS };

/* A drum's lists have room for so many parts and end at the first part without a decay. That the room is the
 * same for all of them lets soundc prove that no drum reads or writes outside of its memory. */
#define MOST_MODES 24u
#define MOST_BURSTS 8u
#define MOST_TONES 2u

/* Levels are g, and g + own at the end of the group's own knob (click, snap, tone). */
typedef struct mode_def {
    float f, t60, g, own;
} mode_def;

/* `rise` in ms is how a burst swells, `after` in ms how long it waits; `hard` 0..1 is how much more a
 * hard stroke has of it. */
typedef struct burst_def {
    uint32_t source;
    float t60, g, own, rise, after, hard;
} burst_def;

/* A sine that starts at f (1 + drop) and falls to f in `bend` seconds. `depth` turns of modulation by a
 * sine at `ratio` times the pitch die as fast as the pitch falls. */
typedef struct tone_def {
    float f, drop, bend, t60, g, ratio, depth;
} tone_def;

/* Noise through a band at f with quality q, or high-passed at `low`, and low-passed at `high`; 0 leaves a
 * filter out. `gate` cuts it into so many pieces a second. */
enum { WHITE, METAL };
typedef struct source_def {
    uint32_t group, raw;
    float f, q, low, high, gate;
} source_def;

typedef struct drum_def {
    uint32_t group;
    float place;             /* added to the page's place, -10 to 10 */
    const mode_def *modes;
    const burst_def *bursts;
    const tone_def *tones;
    float pitch, length, level;  /* factors on all of its parts */
    float contact;           /* ms that the stick stays: the longer, the less treble */
    float drive, drive_own, touch;   /* overload; what is left of the level of a soft stroke then is 1 - touch */
    float steps;             /* levels of an early sampler, 0 for none */
    uint32_t stops;          /* 1 + the drum that a stroke on this one ends */
} drum_def;

typedef struct pad_def {
    uint32_t note, drum;
} pad_def;

typedef struct kit_def {
    float level, drive, dull, room;  /* of the mix: gain, overload, a low-pass in Hz, level of the room */
} kit_def;

#define COUNT(list) (sizeof(list) / sizeof((list)[0]))
#define MODES_OF(list) .modes = (list)
#define BURSTS_OF(list) .bursts = (list)
#define TONES_OF(list) .tones = (list)

/* ---- sources of noise: page, kind, band and its quality, low cut, high cut, pieces a second ---- */

enum {
    S_BEATER, S_AIR, S_ROAR,
    S_WIRES, S_DRY_WIRES, S_SKIN, S_BRIGHT, S_THIN_WIRES, S_HARD_WIRES, S_BRUSH,
    S_PALM, S_FINGERS, S_CLAPS, S_SNAP,
    S_HAT_LOW, S_HAT_MID, S_HAT_HIGH, S_HAT_AIR, S_DARK_LOW, S_DARK_MID, S_THIN, S_SQUARES, S_SQUARE_BAND, S_GRAIN,
    S_TOM,
    S_CRASH_LOW, S_CRASH_MID, S_CRASH_HIGH, S_CRASH_SQUARES,
    S_RIDE_LOW, S_RIDE_MID, S_RIDE_HIGH, S_RIDE_SQUARES,
    S_JINGLE, S_JINGLE_AIR, S_TEETH, S_BEADS, S_SCRAPE, S_SLAP
};

static const source_def sources[] = {
    [S_BEATER] = { KICK, WHITE, 0.0f, 0.0f, 900.0f, 4500.0f, 0.0f },
    [S_AIR] = { KICK, WHITE, 0.0f, 0.0f, 1500.0f, 12000.0f, 0.0f },
    [S_ROAR] = { KICK, WHITE, 0.0f, 0.0f, 700.0f, 9000.0f, 0.0f },
    [S_WIRES] = { SNARE, WHITE, 0.0f, 0.0f, 1400.0f, 9000.0f, 0.0f },
    [S_DRY_WIRES] = { SNARE, WHITE, 0.0f, 0.0f, 1000.0f, 6000.0f, 0.0f },
    [S_SKIN] = { SNARE, WHITE, 0.0f, 0.0f, 500.0f, 5000.0f, 0.0f },
    [S_BRIGHT] = { SNARE, WHITE, 0.0f, 0.0f, 900.0f, 13000.0f, 0.0f },
    [S_THIN_WIRES] = { SNARE, WHITE, 0.0f, 0.0f, 1200.0f, 11000.0f, 0.0f },
    [S_HARD_WIRES] = { SNARE, WHITE, 0.0f, 0.0f, 400.0f, 9000.0f, 0.0f },
    [S_BRUSH] = { SNARE, WHITE, 0.0f, 0.0f, 1800.0f, 7500.0f, 0.0f },
    [S_PALM] = { CLAP, WHITE, 1350.0f, 0.5f, 0.0f, 0.0f, 0.0f },
    [S_FINGERS] = { CLAP, WHITE, 2450.0f, 0.5f, 0.0f, 0.0f, 0.0f },
    [S_CLAPS] = { CLAP, WHITE, 1100.0f, 0.75f, 0.0f, 0.0f, 0.0f },
    [S_SNAP] = { CLAP, WHITE, 2150.0f, 0.22f, 0.0f, 0.0f, 0.0f },
    [S_HAT_LOW] = { HAT, WHITE, 4150.0f, 0.16f, 0.0f, 0.0f, 0.0f },
    [S_HAT_MID] = { HAT, WHITE, 7200.0f, 0.35f, 0.0f, 0.0f, 0.0f },
    [S_HAT_HIGH] = { HAT, WHITE, 10100.0f, 0.3f, 0.0f, 0.0f, 0.0f },
    [S_HAT_AIR] = { HAT, WHITE, 0.0f, 0.0f, 8500.0f, 0.0f, 0.0f },
    [S_DARK_LOW] = { HAT, WHITE, 3300.0f, 0.18f, 0.0f, 0.0f, 0.0f },
    [S_DARK_MID] = { HAT, WHITE, 5200.0f, 0.3f, 0.0f, 0.0f, 0.0f },
    [S_THIN] = { HAT, WHITE, 9100.0f, 0.5f, 5000.0f, 0.0f, 0.0f },
    [S_SQUARES] = { HAT, METAL, 0.0f, 0.0f, 7000.0f, 0.0f, 0.0f },
    [S_SQUARE_BAND] = { HAT, METAL, 9800.0f, 0.25f, 0.0f, 0.0f, 0.0f },
    [S_GRAIN] = { HAT, WHITE, 0.0f, 0.0f, 4200.0f, 11000.0f, 0.0f },
    [S_TOM] = { TOM, WHITE, 0.0f, 0.0f, 500.0f, 4500.0f, 0.0f },
    [S_CRASH_LOW] = { CRASH, WHITE, 1700.0f, 0.9f, 0.0f, 0.0f, 0.0f },
    [S_CRASH_MID] = { CRASH, WHITE, 4800.0f, 0.8f, 0.0f, 0.0f, 0.0f },
    [S_CRASH_HIGH] = { CRASH, WHITE, 0.0f, 0.0f, 7500.0f, 0.0f, 0.0f },
    [S_CRASH_SQUARES] = { CRASH, METAL, 0.0f, 0.0f, 4000.0f, 0.0f, 0.0f },
    [S_RIDE_LOW] = { RIDE, WHITE, 2600.0f, 0.7f, 0.0f, 0.0f, 0.0f },
    [S_RIDE_MID] = { RIDE, WHITE, 5600.0f, 0.7f, 0.0f, 0.0f, 0.0f },
    [S_RIDE_HIGH] = { RIDE, WHITE, 0.0f, 0.0f, 8500.0f, 0.0f, 0.0f },
    [S_RIDE_SQUARES] = { RIDE, METAL, 0.0f, 0.0f, 6000.0f, 0.0f, 0.0f },
    [S_JINGLE] = { PERC, WHITE, 8200.0f, 0.12f, 0.0f, 0.0f, 0.0f },
    [S_JINGLE_AIR] = { PERC, WHITE, 0.0f, 0.0f, 7000.0f, 14000.0f, 0.0f },
    [S_TEETH] = { PERC, WHITE, 2600.0f, 0.12f, 0.0f, 0.0f, 26.0f },
    [S_BEADS] = { PERC, WHITE, 0.0f, 0.0f, 4500.0f, 11500.0f, 0.0f },
    [S_SCRAPE] = { PERC, WHITE, 3300.0f, 0.3f, 0.0f, 0.0f, 84.0f },
    [S_SLAP] = { PERC, WHITE, 0.0f, 0.0f, 900.0f, 6000.0f, 0.0f },
};

/* ---- bass drums ---- */

static const mode_def kick_wood_modes[MOST_MODES] = {
    { 58.0f, 0.42f, 1.43f, 0.0f }, { 97.0f, 0.2f, 0.5f, 0.0f }, { 141.0f, 0.13f, 0.2f, 0.0f }, { 171.0f, 0.1f, 0.27f, 0.0f },
    { 1900.0f, 0.012f, 2.0f, 60.0f }, { 3100.0f, 0.008f, 2.0f, 90.0f },
};
static const burst_def kick_wood_bursts[MOST_BURSTS] = { { S_BEATER, 0.018f, 0.1f, 1.3f, 0.0f, 0.0f, 0.3f } };
#define KICK_WOOD { KICK, 0.0f, MODES_OF(kick_wood_modes), BURSTS_OF(kick_wood_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 3.2f, .drive = 1.0f }
#define KICK_ROOM { KICK, 0.0f, MODES_OF(kick_wood_modes), BURSTS_OF(kick_wood_bursts), \
    .pitch = 0.95f, .length = 1.5f, .level = 1.0f, .contact = 3.2f, .drive = 1.0f }
static const mode_def kick_dry_modes[MOST_MODES] = {
    { 68.0f, 0.17f, 1.65f, 0.0f }, { 118.0f, 0.1f, 0.6f, 0.0f }, { 176.0f, 0.06f, 0.2f, 0.0f }, { 2600.0f, 0.009f, 0.5f, 20.0f },
};
static const burst_def kick_dry_bursts[MOST_BURSTS] = { { S_BEATER, 0.01f, 0.05f, 0.5f, 0.0f, 0.0f, 0.0f } };
#define KICK_DRY { KICK, 0.0f, MODES_OF(kick_dry_modes), BURSTS_OF(kick_dry_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 2.4f, .drive = 1.0f }
static const mode_def kick_soft_modes[MOST_MODES] = {
    { 62.0f, 0.36f, 1.5f, 0.0f }, { 104.0f, 0.18f, 0.35f, 0.0f }, { 151.0f, 0.12f, 0.15f, 0.0f }, { 1800.0f, 0.012f, 2.0f, 30.0f },
};
static const burst_def kick_soft_bursts[MOST_BURSTS] = { { S_BEATER, 0.016f, 0.02f, 0.25f, 0.0f, 0.0f, 0.3f } };
#define KICK_SOFT { KICK, 0.0f, MODES_OF(kick_soft_modes), BURSTS_OF(kick_soft_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 5.0f }
static const tone_def kick_deep_tones[MOST_TONES] = { { 49.0f, 1.6f, 0.05f, 1.1f, 1.05f, 0.0f, 0.0f } };
static const burst_def kick_deep_bursts[MOST_BURSTS] = { { S_BEATER, 0.004f, 0.02f, 0.9f, 0.0f, 0.0f, 0.0f } };
#define KICK_DEEP { KICK, 0.0f, TONES_OF(kick_deep_tones), BURSTS_OF(kick_deep_bursts), .pitch = 1.0f, .length = 1.0f, .level = 1.0f }
static const tone_def kick_club_tones[MOST_TONES] = { { 52.0f, 5.5f, 0.09f, 0.45f, 1.6f, 0.0f, 0.0f } };
static const burst_def kick_club_bursts[MOST_BURSTS] = { { S_AIR, 0.012f, 0.0f, 1.0f, 0.0f, 0.0f, 0.0f } };
#define KICK_CLUB { KICK, 0.0f, TONES_OF(kick_club_tones), BURSTS_OF(kick_club_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 1.0f }
#define KICK_CRUSHED { KICK, 0.0f, TONES_OF(kick_club_tones), BURSTS_OF(kick_club_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 1.0f, .steps = 14.0f }
static const tone_def kick_fm_tones[MOST_TONES] = { { 50.0f, 3.0f, 0.07f, 0.4f, 1.3f, 2.4f, 0.4f } };
static const burst_def kick_fm_bursts[MOST_BURSTS] = { { S_AIR, 0.006f, 0.0f, 1.2f, 0.0f, 0.0f, 0.0f } };
#define KICK_FM { KICK, 0.0f, TONES_OF(kick_fm_tones), BURSTS_OF(kick_fm_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 1.0f }
static const tone_def kick_hard_tones[MOST_TONES] = { { 47.0f, 7.0f, 0.13f, 0.6f, 1.0f, 0.0f, 0.0f } };
static const burst_def kick_hard_bursts[MOST_BURSTS] = { { S_ROAR, 0.02f, 0.2f, 0.4f, 0.0f, 0.0f, 0.0f } };
#define KICK_HARD { KICK, 0.0f, TONES_OF(kick_hard_tones), BURSTS_OF(kick_hard_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 2.0f, .drive_own = 10.0f, .touch = 0.7f }

/* ---- snare drums: a skin, and wires that rattle for longer the harder the stroke ---- */

static const mode_def snare_wood_modes[MOST_MODES] = {
    { 185.0f, 0.16f, 1.1f, 0.0f }, { 278.0f, 0.12f, 0.3f, 0.0f }, { 332.0f, 0.1f, 0.8f, 0.0f }, { 447.0f, 0.07f, 0.3f, 0.0f },
    { 510.0f, 0.06f, 0.4f, 0.0f }, { 736.0f, 0.04f, 0.3f, 0.0f },
};
static const burst_def snare_wood_bursts[MOST_BURSTS] = {
    { S_WIRES, 0.22f, 0.27f, 1.43f, 0.0f, 0.0f, 0.6f }, { S_SKIN, 0.02f, 0.55f, 0.0f, 0.0f, 0.0f, 0.0f },
};
#define SNARE_WOOD { SNARE, 0.0f, MODES_OF(snare_wood_modes), BURSTS_OF(snare_wood_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 1.1f, .drive = 1.0f }
#define SNARE_ROOM { SNARE, 0.0f, MODES_OF(snare_wood_modes), BURSTS_OF(snare_wood_bursts), \
    .pitch = 0.94f, .length = 1.15f, .level = 1.0f, .contact = 1.1f, .drive = 1.0f, .touch = 0.5f }
static const mode_def snare_dry_modes[MOST_MODES] = {
    { 210.0f, 0.08f, 1.2f, 0.0f }, { 316.0f, 0.06f, 0.3f, 0.0f }, { 372.0f, 0.05f, 0.6f, 0.0f }, { 561.0f, 0.035f, 0.3f, 0.0f },
};
static const burst_def snare_dry_bursts[MOST_BURSTS] = {
    { S_DRY_WIRES, 0.1f, 0.24f, 1.2f, 0.0f, 0.0f, 0.6f }, { S_SKIN, 0.012f, 0.3f, 0.0f, 0.0f, 0.0f, 0.0f },
};
#define SNARE_DRY { SNARE, 0.0f, MODES_OF(snare_dry_modes), BURSTS_OF(snare_dry_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 1.2f, .drive = 1.0f }
static const tone_def snare_analog_tones[MOST_TONES] = {
    { 178.0f, 0.5f, 0.02f, 0.13f, 0.7f, 0.0f, 0.0f }, { 331.0f, 0.5f, 0.02f, 0.09f, 0.5f, 0.0f, 0.0f },
};
static const burst_def snare_analog_bursts[MOST_BURSTS] = { { S_THIN_WIRES, 0.26f, 0.2f, 1.1f, 0.0f, 0.0f, 0.6f } };
#define SNARE_ANALOG { SNARE, 0.0f, TONES_OF(snare_analog_tones), BURSTS_OF(snare_analog_bursts), .pitch = 1.0f, .length = 1.0f, .level = 1.0f }
static const tone_def snare_club_tones[MOST_TONES] = { { 196.0f, 1.5f, 0.03f, 0.15f, 1.15f, 0.0f, 0.0f } };
static const burst_def snare_club_bursts[MOST_BURSTS] = { { S_BRIGHT, 0.2f, 0.4f, 1.55f, 0.0f, 0.0f, 0.0f } };
#define SNARE_CLUB { SNARE, 0.0f, TONES_OF(snare_club_tones), BURSTS_OF(snare_club_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 1.0f }
#define SNARE_CRUSHED { SNARE, 0.0f, TONES_OF(snare_club_tones), BURSTS_OF(snare_club_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 1.0f, .steps = 13.0f }
static const tone_def snare_fm_tones[MOST_TONES] = { { 188.0f, 1.0f, 0.04f, 0.12f, 1.1f, 1.41f, 0.3f }, { 402.0f, 0.4f, 0.02f, 0.07f, 0.5f, 0.0f, 0.0f } };
static const burst_def snare_fm_bursts[MOST_BURSTS] = { { S_THIN_WIRES, 0.16f, 0.3f, 1.4f, 0.0f, 0.0f, 0.3f } };
#define SNARE_FM { SNARE, 0.0f, TONES_OF(snare_fm_tones), BURSTS_OF(snare_fm_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 1.0f }
static const tone_def snare_hard_tones[MOST_TONES] = { { 150.0f, 2.0f, 0.05f, 0.12f, 1.5f, 1.0f, 0.5f } };
static const burst_def snare_hard_bursts[MOST_BURSTS] = { { S_HARD_WIRES, 0.24f, 0.1f, 4.8f, 0.0f, 0.0f, 0.0f } };
#define SNARE_HARD { SNARE, 0.0f, TONES_OF(snare_hard_tones), BURSTS_OF(snare_hard_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 1.0f, .touch = 0.7f }
static const mode_def snare_brush_modes[MOST_MODES] = { { 190.0f, 0.14f, 0.4f, 0.0f }, { 285.0f, 0.1f, 0.12f, 0.0f }, { 340.0f, 0.08f, 0.25f, 0.0f } };
static const burst_def snare_brush_bursts[MOST_BURSTS] = {
    { S_BRUSH, 0.3f, 0.35f, 0.6f, 16.0f, 0.0f, 0.3f }, { S_BRUSH, 0.02f, 0.25f, 0.0f, 0.0f, 0.0f, 0.5f },
};
#define SNARE_BRUSH { SNARE, 0.0f, MODES_OF(snare_brush_modes), BURSTS_OF(snare_brush_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 2.5f }
static const mode_def snare_hand_modes[MOST_MODES] = { { 370.0f, 0.26f, 1.1f, 0.0f }, { 555.0f, 0.13f, 0.3f, 0.0f }, { 690.0f, 0.1f, 0.4f, 0.7f } };
static const burst_def snare_hand_bursts[MOST_BURSTS] = { { S_SKIN, 0.02f, 0.1f, 0.5f, 0.0f, 0.0f, 0.3f } };
#define SNARE_HAND { SNARE, 0.0f, MODES_OF(snare_hand_modes), BURSTS_OF(snare_hand_bursts), \
    .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 2.0f }

/* ---- sticks and clicks ---- */

static const mode_def stick_wood_modes[MOST_MODES] = {
    { 480.0f, 0.05f, 0.55f, 0.0f }, { 1720.0f, 0.03f, 1.1f, 0.0f }, { 2480.0f, 0.022f, 0.85f, 0.0f }, { 3650.0f, 0.015f, 0.4f, 0.0f },
};
#define STICK_WOOD { STICK, 0.0f, MODES_OF(stick_wood_modes), .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 0.3f }
static const mode_def stick_analog_modes[MOST_MODES] = { { 455.0f, 0.045f, 1.8f, 0.0f }, { 1667.0f, 0.045f, 2.0f, 0.0f } };
#define STICK_ANALOG { STICK, 0.0f, MODES_OF(stick_analog_modes), .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .drive = 0.9f, .touch = 0.7f }
static const mode_def clave_modes[MOST_MODES] = { { 2500.0f, 0.07f, 1.4f, 0.0f }, { 5300.0f, 0.03f, 0.6f, 0.0f } };
#define STICK_CLAVE { STICK, 0.0f, MODES_OF(clave_modes), .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 0.25f }

/* ---- hands: three short strokes before the last one ---- */

static const burst_def clap_hands_bursts[MOST_BURSTS] = {
    { S_PALM, 0.02f, 2.6f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_PALM, 0.02f, 2.1f, 0.0f, 0.0f, 10.0f, 0.0f }, { S_PALM, 0.02f, 2.3f, 0.0f, 0.0f, 20.0f, 0.0f },
    { S_PALM, 0.09f, 1.0f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_FINGERS, 0.02f, 1.8f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_FINGERS, 0.02f, 1.5f, 0.0f, 0.0f, 10.7f, 0.0f },
    { S_FINGERS, 0.02f, 1.6f, 0.0f, 0.0f, 21.3f, 0.0f }, { S_FINGERS, 0.09f, 0.7f, 0.0f, 0.0f, 0.0f, 0.0f },
};
#define CLAP_HANDS { CLAP, 0.0f, BURSTS_OF(clap_hands_bursts), .pitch = 1.0f, .length = 1.0f, .level = 1.0f }
static const burst_def clap_analog_bursts[MOST_BURSTS] = {
    { S_CLAPS, 0.02f, 3.0f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_CLAPS, 0.02f, 2.4f, 0.0f, 0.0f, 11.0f, 0.0f }, { S_CLAPS, 0.02f, 2.7f, 0.0f, 0.0f, 22.0f, 0.0f },
    { S_CLAPS, 0.16f, 1.6f, 0.0f, 0.0f, 0.0f, 0.0f },
};
#define CLAP_ANALOG { CLAP, 0.0f, BURSTS_OF(clap_analog_bursts), .pitch = 1.0f, .length = 1.0f, .level = 1.0f }
static const burst_def snap_bursts[MOST_BURSTS] = { { S_SNAP, 0.012f, 4.0f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_SNAP, 0.05f, 2.0f, 0.0f, 0.0f, 10.0f, 0.0f } };
static const mode_def snap_modes[MOST_MODES] = { { 1500.0f, 0.03f, 0.4f, 0.0f } };
#define FINGER_SNAP { CLAP, 0.0f, BURSTS_OF(snap_bursts), MODES_OF(snap_modes), .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 0.4f }

/* ---- hi-hats: closed, by the pedal and open, of the same plates; both of the first end the open one ---- */

#define HATS(bursts, gain) \
    [HAT_CLOSED] = { HAT, 0.0f, BURSTS_OF(bursts), .pitch = 1.0f, .length = 0.075f, .level = (gain), .stops = 1u + HAT_OPEN }, \
    [HAT_PEDAL] = { HAT, 0.0f, BURSTS_OF(bursts), .pitch = 1.0f, .length = 0.045f, .level = 0.7f * (gain), .stops = 1u + HAT_OPEN }, \
    [HAT_OPEN] = { HAT, 0.0f, BURSTS_OF(bursts), .pitch = 1.0f, .length = 1.0f, .level = (gain), .stops = 1u + HAT_CLOSED }
static const burst_def hat_plate_bursts[MOST_BURSTS] = {
    { S_HAT_LOW, 1.1f, 0.4f, -0.1f, 0.0f, 0.0f, 0.0f }, { S_HAT_MID, 1.0f, 0.8f, 0.0f, 0.0f, 0.0f, 0.0f },
    { S_HAT_HIGH, 0.9f, 0.55f, 0.0f, 0.0f, 0.0f, 0.2f }, { S_HAT_AIR, 0.8f, 0.3f, 1.0f, 0.0f, 0.0f, 0.3f },
};
static const burst_def hat_dark_bursts[MOST_BURSTS] = {
    { S_DARK_LOW, 1.0f, 0.8f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_DARK_MID, 0.9f, 0.95f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_HAT_AIR, 0.7f, 0.16f, 0.65f, 0.0f, 0.0f, 0.3f },
};
static const burst_def hat_thin_bursts[MOST_BURSTS] = {
    { S_DARK_MID, 0.7f, 0.2f, 0.0f, 3.0f, 0.0f, 0.0f }, { S_THIN, 1.1f, 0.7f, 0.0f, 1.0f, 0.0f, 0.0f }, { S_HAT_AIR, 1.3f, 0.2f, 0.9f, 0.0f, 0.0f, 0.4f },
};
static const burst_def hat_metal_bursts[MOST_BURSTS] = { { S_SQUARES, 0.9f, 1.3f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_HAT_AIR, 0.7f, 0.0f, 0.9f, 0.0f, 0.0f, 0.0f } };
static const burst_def hat_digital_bursts[MOST_BURSTS] = { { S_SQUARE_BAND, 0.8f, 3.0f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_HAT_AIR, 0.6f, 0.05f, 0.9f, 0.0f, 0.0f, 0.0f } };
static const burst_def hat_shaker_bursts[MOST_BURSTS] = { { S_GRAIN, 0.8f, 1.5f, -0.4f, 4.0f, 0.0f, 0.0f }, { S_HAT_AIR, 0.7f, 0.0f, 0.9f, 4.0f, 0.0f, 0.0f } };

/* ---- tom-toms: six drums, the low ones on the left ---- */

#define TOM_DRUM(size, side, lasts, stick, ...) \
    { TOM, side, __VA_ARGS__, .pitch = size, .length = (lasts) / (size), .level = 1.0f, .contact = stick }
#define TOMS(lasts, stick, ...) \
    [TOM_1] = TOM_DRUM(0.72f, -3.5f, lasts, stick, __VA_ARGS__), [TOM_2] = TOM_DRUM(0.84f, -2.1f, lasts, stick, __VA_ARGS__), \
    [TOM_3] = TOM_DRUM(1.0f, -0.7f, lasts, stick, __VA_ARGS__), [TOM_4] = TOM_DRUM(1.19f, 0.7f, lasts, stick, __VA_ARGS__), \
    [TOM_5] = TOM_DRUM(1.41f, 2.1f, lasts, stick, __VA_ARGS__), [TOM_6] = TOM_DRUM(1.68f, 3.5f, lasts, stick, __VA_ARGS__)
static const mode_def tom_wood_modes[MOST_MODES] = {
    { 112.0f, 0.6f, 1.05f, 0.0f }, { 168.0f, 0.33f, 0.55f, 0.0f }, { 222.0f, 0.22f, 0.27f, 0.0f }, { 273.0f, 0.17f, 0.17f, 0.0f },
    { 327.0f, 0.13f, 0.12f, 0.0f }, { 381.0f, 0.1f, 0.08f, 0.0f },
};
static const burst_def tom_bursts[MOST_BURSTS] = { { S_TOM, 0.03f, 0.2f, 0.0f, 0.0f, 0.0f, 0.5f } };
static const mode_def tom_jazz_modes[MOST_MODES] = {
    { 142.0f, 0.95f, 1.05f, 0.0f }, { 216.0f, 0.5f, 0.4f, 0.0f }, { 291.0f, 0.36f, 0.32f, 0.0f }, { 358.0f, 0.25f, 0.16f, 0.0f },
};
static const burst_def tom_soft_bursts[MOST_BURSTS] = { { S_TOM, 0.02f, 0.08f, 0.0f, 0.0f, 0.0f, 0.5f } };
static const mode_def tom_dry_modes[MOST_MODES] = { { 130.0f, 0.22f, 1.2f, 0.0f }, { 195.0f, 0.12f, 0.6f, 0.0f }, { 257.0f, 0.08f, 0.25f, 0.0f }, { 317.0f, 0.06f, 0.15f, 0.0f } };
static const mode_def tom_hand_modes[MOST_MODES] = { { 210.0f, 0.32f, 1.1f, 0.0f }, { 334.0f, 0.18f, 0.3f, 0.0f }, { 395.0f, 0.12f, 0.45f, 0.0f }, { 610.0f, 0.06f, 0.2f, 0.0f } };
#define TOMS_WOOD TOMS(1.0f, 1.8f, MODES_OF(tom_wood_modes), BURSTS_OF(tom_bursts))
#define TOMS_JAZZ TOMS(1.0f, 2.6f, MODES_OF(tom_jazz_modes), BURSTS_OF(tom_soft_bursts))
#define TOMS_DRY TOMS(1.0f, 1.6f, MODES_OF(tom_dry_modes), BURSTS_OF(tom_bursts))
#define TOMS_HAND TOMS(1.0f, 2.0f, MODES_OF(tom_hand_modes), BURSTS_OF(tom_bursts))
static const tone_def tom_analog_tones[MOST_TONES] = { { 98.0f, 0.6f, 0.12f, 0.5f, 1.0f, 0.0f, 0.0f } };
static const burst_def tom_analog_bursts[MOST_BURSTS] = { { S_TOM, 0.06f, 0.2f, 0.0f, 0.0f, 0.0f, 0.0f } };
static const tone_def tom_sweep_tones[MOST_TONES] = { { 90.0f, 2.5f, 0.25f, 0.45f, 1.0f, 0.0f, 0.0f } };
static const tone_def tom_fm_tones[MOST_TONES] = { { 118.0f, 1.2f, 0.1f, 0.38f, 1.0f, 1.71f, 0.45f } };
#define TOMS_ANALOG TOMS(1.0f, 0.0f, TONES_OF(tom_analog_tones), BURSTS_OF(tom_analog_bursts))
#define TOMS_SWEEP TOMS(1.0f, 0.0f, TONES_OF(tom_sweep_tones), BURSTS_OF(tom_bursts))
#define TOMS_FM TOMS(1.0f, 0.0f, TONES_OF(tom_fm_tones), BURSTS_OF(tom_soft_bursts))

/* ---- cymbals: each a plate of its own ----
 * The modes that stand out, and for the crowd of the others three bands of noise: a higher band starts
 * sooner, dies sooner and grows more with the stroke. */

static const mode_def crash_plate[MOST_MODES] = {
    { 342.0f, 3.32f, 0.006f, 0.0f }, { 651.0f, 3.96f, 0.011f, 0.0f }, { 911.0f, 4.09f, 0.015f, 0.0f },
    { 1110.0f, 3.65f, 0.025f, 0.0f }, { 1325.0f, 4.73f, 0.030f, 0.0f }, { 1550.0f, 4.55f, 0.031f, 0.0f },
    { 1959.0f, 4.13f, 0.051f, 0.0f }, { 2390.0f, 4.56f, 0.040f, 0.0f }, { 2675.0f, 3.55f, 0.043f, 0.0f },
    { 2972.0f, 3.52f, 0.065f, 0.0f }, { 3342.0f, 3.60f, 0.060f, 0.0f }, { 3714.0f, 3.12f, 0.041f, 0.0f },
    { 4008.0f, 3.39f, 0.061f, 0.0f }, { 4337.0f, 3.28f, 0.058f, 0.0f }, { 4670.0f, 3.37f, 0.065f, 0.0f },
    { 4995.0f, 3.07f, 0.057f, 0.0f }, { 5506.0f, 2.66f, 0.063f, 0.0f }, { 6066.0f, 2.56f, 0.042f, 0.0f },
    { 6577.0f, 2.43f, 0.039f, 0.0f }, { 6881.0f, 2.53f, 0.051f, 0.0f }, { 7360.0f, 2.06f, 0.053f, 0.0f },
    { 7893.0f, 2.07f, 0.042f, 0.0f }, { 8361.0f, 2.15f, 0.044f, 0.0f }, { 8848.0f, 1.54f, 0.038f, 0.0f },
};
static const mode_def splash_plate[MOST_MODES] = {
    { 718.2f, 3.32f, 0.006f, 0.0f }, { 1367.1f, 3.96f, 0.011f, 0.0f }, { 1913.1f, 4.09f, 0.015f, 0.0f },
    { 2331.0f, 3.65f, 0.025f, 0.0f }, { 2782.5f, 4.73f, 0.030f, 0.0f }, { 3255.0f, 4.55f, 0.031f, 0.0f },
    { 4113.9f, 4.13f, 0.051f, 0.0f }, { 5019.0f, 4.56f, 0.040f, 0.0f }, { 5617.5f, 3.55f, 0.043f, 0.0f },
    { 6241.2f, 3.52f, 0.065f, 0.0f }, { 7018.2f, 3.60f, 0.060f, 0.0f }, { 7799.4f, 3.12f, 0.041f, 0.0f },
};
static const mode_def china_plate[MOST_MODES] = {
    { 236.0f, 2.73f, 0.008f, 0.0f }, { 674.0f, 2.91f, 0.026f, 0.0f }, { 1048.0f, 3.09f, 0.034f, 0.0f },
    { 1446.0f, 2.84f, 0.071f, 0.0f }, { 1771.0f, 3.49f, 0.057f, 0.0f }, { 2212.0f, 3.54f, 0.070f, 0.0f },
    { 2747.0f, 3.05f, 0.105f, 0.0f }, { 3066.0f, 2.88f, 0.030f, 0.0f }, { 3365.0f, 2.55f, 0.034f, 0.0f },
    { 3661.0f, 2.62f, 0.041f, 0.0f }, { 4219.0f, 2.60f, 0.042f, 0.0f }, { 4689.0f, 2.32f, 0.046f, 0.0f },
    { 5098.0f, 2.55f, 0.055f, 0.0f }, { 5715.0f, 1.93f, 0.047f, 0.0f }, { 6135.0f, 1.67f, 0.036f, 0.0f },
    { 6767.0f, 1.94f, 0.034f, 0.0f },
};
static const mode_def ride_plate[MOST_MODES] = {
    { 405.0f, 5.68f, 0.004f, 0.0f }, { 857.0f, 6.13f, 0.011f, 0.0f }, { 1363.0f, 6.06f, 0.010f, 0.0f },
    { 1899.0f, 6.78f, 0.075f, 0.0f }, { 2212.0f, 5.46f, 0.079f, 0.0f }, { 2665.0f, 4.85f, 0.084f, 0.0f },
    { 3030.0f, 6.16f, 0.070f, 0.0f }, { 3587.0f, 5.61f, 0.064f, 0.0f }, { 3952.0f, 4.38f, 0.086f, 0.0f },
    { 4279.0f, 4.32f, 0.098f, 0.0f }, { 4691.0f, 4.99f, 0.104f, 0.0f }, { 5142.0f, 4.27f, 0.103f, 0.0f },
    { 5755.0f, 4.39f, 0.066f, 0.0f }, { 6398.0f, 3.96f, 0.095f, 0.0f }, { 6905.0f, 2.96f, 0.062f, 0.0f },
    { 7363.0f, 2.90f, 0.047f, 0.0f }, { 8033.0f, 2.96f, 0.040f, 0.0f }, { 8608.0f, 2.83f, 0.046f, 0.0f },
    { 9269.0f, 2.35f, 0.042f, 0.0f }, { 10062.0f, 2.42f, 0.032f, 0.0f },
};
static const burst_def crash_bursts[MOST_BURSTS] = {
    { S_CRASH_LOW, 3.6f, 0.22f, 0.0f, 25.0f, 0.0f, 0.1f }, { S_CRASH_MID, 2.8f, 0.5f, 0.0f, 9.0f, 0.0f, 0.2f }, { S_CRASH_HIGH, 1.5f, 0.6f, 0.0f, 2.0f, 0.0f, 0.5f },
};
static const burst_def splash_bursts[MOST_BURSTS] = { { S_CRASH_MID, 2.4f, 0.35f, 0.0f, 3.0f, 0.0f, 0.1f }, { S_CRASH_HIGH, 2.0f, 0.75f, 0.0f, 1.0f, 0.0f, 0.4f } };
static const burst_def china_bursts[MOST_BURSTS] = {
    { S_CRASH_LOW, 3.0f, 0.7f, 0.0f, 9.0f, 0.0f, 0.2f }, { S_CRASH_MID, 2.2f, 0.45f, 0.0f, 3.0f, 0.0f, 0.3f }, { S_CRASH_HIGH, 0.7f, 0.25f, 0.0f, 0.5f, 0.0f, 0.5f },
};
#define CYMBAL(side, size, lasts, gain, ...) \
    { CRASH, side, __VA_ARGS__, .pitch = size, .length = lasts, .level = gain, .contact = 0.06f }
/* Two crashes, the second one larger and to the right, a splash and a china; `size` and `lasts` are of the first */
#define CRASHES(size, lasts, gain) \
    [CRASH_1] = CYMBAL(0.0f, size, lasts, gain, MODES_OF(crash_plate), BURSTS_OF(crash_bursts)), \
    [CRASH_2] = CYMBAL(8.0f, 0.83f * (size), 1.25f * (lasts), gain, MODES_OF(crash_plate), BURSTS_OF(crash_bursts)), \
    [SPLASH] = CYMBAL(3.0f, size, 0.32f * (lasts), 0.9f * (gain), MODES_OF(splash_plate), BURSTS_OF(splash_bursts)), \
    [CHINA] = CYMBAL(6.0f, size, 0.55f * (lasts), gain, MODES_OF(china_plate), BURSTS_OF(china_bursts))
static const burst_def square_bursts[MOST_BURSTS] = { { S_CRASH_SQUARES, 2.2f, 1.3f, 0.0f, 1.0f, 0.0f, 0.0f }, { S_CRASH_HIGH, 1.6f, 0.3f, 0.0f, 0.0f, 0.0f, 0.2f } };
static const burst_def square_splash_bursts[MOST_BURSTS] = { { S_CRASH_SQUARES, 2.0f, 0.6f, 0.0f, 1.0f, 0.0f, 0.0f }, { S_CRASH_HIGH, 2.0f, 0.7f, 0.0f, 0.0f, 0.0f, 0.0f } };
static const burst_def square_china_bursts[MOST_BURSTS] = { { S_CRASH_SQUARES, 2.0f, 1.0f, 0.0f, 1.0f, 0.0f, 0.0f }, { S_CRASH_LOW, 1.8f, 0.8f, 0.0f, 0.0f, 0.0f, 0.0f } };
static const burst_def static_bursts[MOST_BURSTS] = { { S_CRASH_MID, 1.8f, 0.6f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_CRASH_HIGH, 1.8f, 0.7f, 0.0f, 0.0f, 0.0f, 0.0f } };
static const burst_def static_splash_bursts[MOST_BURSTS] = { { S_CRASH_HIGH, 2.0f, 1.1f, 0.0f, 0.0f, 0.0f, 0.0f } };
static const burst_def static_china_bursts[MOST_BURSTS] = { { S_CRASH_LOW, 1.8f, 0.7f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_CRASH_MID, 1.6f, 0.6f, 0.0f, 0.0f, 0.0f, 0.0f } };
#define CRASHES_OF(kind, lasts, gain) \
    [CRASH_1] = CYMBAL(0.0f, 1.0f, lasts, gain, BURSTS_OF(kind##_bursts)), [CRASH_2] = CYMBAL(8.0f, 1.0f, 1.5f * (lasts), 0.85f * (gain), BURSTS_OF(kind##_bursts)), \
    [SPLASH] = CYMBAL(3.0f, 1.0f, 0.3f * (lasts), gain, BURSTS_OF(kind##_splash_bursts)), [CHINA] = CYMBAL(6.0f, 1.0f, 0.6f * (lasts), gain, BURSTS_OF(kind##_china_bursts))
#define CRASHES_SQUARE CRASHES_OF(square, 1.0f, 1.0f)
#define CRASHES_STATIC CRASHES_OF(static, 1.0f, 1.0f)

/* The tip of a stick on the bow of the ride, and on its cup */
static const burst_def ride_bursts[MOST_BURSTS] = {
    { S_RIDE_LOW, 4.5f, 0.06f, 0.0f, 20.0f, 0.0f, 0.2f }, { S_RIDE_MID, 3.2f, 0.09f, 0.0f, 6.0f, 0.0f, 0.3f }, { S_RIDE_HIGH, 1.6f, 0.12f, 0.0f, 1.0f, 0.0f, 0.3f },
};
static const mode_def cup_modes[MOST_MODES] = {
    { 638.0f, 2.2f, 0.1f, 0.0f }, { 1250.0f, 2.4f, 0.32f, 0.0f }, { 2590.0f, 1.7f, 0.26f, 0.0f }, { 4310.0f, 1.1f, 0.16f, 0.0f }, { 6220.0f, 0.7f, 0.1f, 0.0f }, { 8330.0f, 0.5f, 0.05f, 0.0f },
};
static const burst_def cup_bursts[MOST_BURSTS] = { { S_RIDE_MID, 1.5f, 0.05f, 0.0f, 2.0f, 0.0f, 0.3f } };
#define RIDES(size, lasts, gain) \
    [RIDE_BOW] = { RIDE, 0.0f, MODES_OF(ride_plate), BURSTS_OF(ride_bursts), .pitch = (size), .length = (lasts), .level = (gain), .contact = 0.05f }, \
    [RIDE_CUP] = { RIDE, 0.0f, MODES_OF(cup_modes), BURSTS_OF(cup_bursts), .pitch = 1.0f, .length = (lasts), .level = (gain), .contact = 0.05f }
static const burst_def square_ride_bursts[MOST_BURSTS] = { { S_RIDE_SQUARES, 1.7f, 0.8f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_RIDE_HIGH, 1.0f, 0.2f, 0.0f, 0.0f, 0.0f, 0.0f } };
#define RIDES_SQUARE \
    [RIDE_BOW] = { RIDE, 0.0f, BURSTS_OF(square_ride_bursts), .pitch = 1.0f, .length = 1.0f, .level = 1.0f }, \
    [RIDE_CUP] = { RIDE, 0.0f, MODES_OF(cup_modes), BURSTS_OF(cup_bursts), .pitch = 1.0f, .length = 0.4f, .level = 1.0f }
static const mode_def bell_ride_modes[MOST_MODES] = {
    { 780.0f, 1.0f, 0.35f, 0.0f }, { 1930.0f, 0.9f, 0.35f, 0.0f }, { 3140.0f, 0.7f, 0.35f, 0.0f }, { 5170.0f, 0.5f, 0.2f, 0.0f }, { 7420.0f, 0.4f, 0.12f, 0.0f },
};
#define RIDES_BELL \
    [RIDE_BOW] = { RIDE, 0.0f, MODES_OF(bell_ride_modes), BURSTS_OF(ride_bursts), .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = 0.1f }, \
    [RIDE_CUP] = { RIDE, 0.0f, MODES_OF(cup_modes), BURSTS_OF(cup_bursts), .pitch = 1.0f, .length = 0.5f, .level = 1.0f }

/* ---- small percussion ---- */

static const burst_def tambourine_bursts[MOST_BURSTS] = {
    { S_JINGLE, 0.02f, 2.4f, 0.0f, 0.0f, 0.0f, 0.0f }, { S_JINGLE_AIR, 0.02f, 0.9f, 0.0f, 0.0f, 0.0f, 0.0f },
    { S_JINGLE, 0.16f, 1.4f, 0.0f, 0.0f, 19.0f, 0.0f }, { S_JINGLE_AIR, 0.16f, 0.6f, 0.0f, 0.0f, 19.0f, 0.0f },
};
#define PERC_BURSTS(list, side) { PERC, side, BURSTS_OF(list), .pitch = 1.0f, .length = 1.0f, .level = 1.0f }
#define PERC_MODES(list, side, stick) { PERC, side, MODES_OF(list), .pitch = 1.0f, .length = 1.0f, .level = 1.0f, .contact = (stick) }
#define TAMBOURINE PERC_BURSTS(tambourine_bursts, 0.0f)
static const mode_def cowbell_modes[MOST_MODES] = {
    { 562.0f, 0.28f, 0.3f, 0.0f }, { 845.0f, 0.28f, 0.3f, 0.0f }, { 1686.0f, 0.24f, 0.22f, 0.0f }, { 2535.0f, 0.22f, 0.28f, 0.0f },
    { 2810.0f, 0.2f, 0.22f, 0.0f }, { 4225.0f, 0.1f, 0.12f, 0.0f },
};
#define COWBELL PERC_MODES(cowbell_modes, 0.0f, 0.1f)
static const mode_def cowbell_bar_modes[MOST_MODES] = {
    { 587.0f, 0.18f, 0.85f, 0.0f }, { 888.0f, 0.14f, 0.7f, 0.0f }, { 2210.0f, 0.07f, 0.6f, 0.0f }, { 3390.0f, 0.05f, 0.4f, 0.0f },
};
#define COWBELL_BAR PERC_MODES(cowbell_bar_modes, 0.0f, 0.35f)
static const burst_def vibraslap_bursts[MOST_BURSTS] = { { S_TEETH, 0.9f, 4.5f, 0.0f, 0.0f, 0.0f, 0.0f } };
#define VIBRASLAP PERC_BURSTS(vibraslap_bursts, 0.0f)
static const burst_def shaker_bursts[MOST_BURSTS] = { { S_BEADS, 0.1f, 1.7f, 0.0f, 18.0f, 0.0f, 0.0f } };
#define SHAKER PERC_BURSTS(shaker_bursts, 0.0f)
#define PERC_CLAVE PERC_MODES(clave_modes, 0.0f, 0.25f)
static const mode_def agogo_modes[MOST_MODES] = { { 925.0f, 0.3f, 0.75f, 0.0f }, { 2480.0f, 0.18f, 0.45f, 0.0f }, { 3720.0f, 0.09f, 0.2f, 0.0f } };
#define AGOGO PERC_MODES(agogo_modes, 0.0f, 0.3f)
static const tone_def blip_tones[MOST_TONES] = { { 980.0f, 1.0f, 0.05f, 0.09f, 0.8f, 0.0f, 0.0f } };
#define BLIP { PERC, 0.0f, TONES_OF(blip_tones), .pitch = 1.0f, .length = 1.0f, .level = 1.0f }

/* ---- the notes ---- */

/* The drums that every kit has, in this order; a kit with hand drums adds its own behind them. */
enum {
    KICK_DRUM, SNARE_DRUM, SIDE_STICK, CLAPS, HAT_CLOSED, HAT_PEDAL, HAT_OPEN,
    TOM_1, TOM_2, TOM_3, TOM_4, TOM_5, TOM_6, CRASH_1, CRASH_2, SPLASH, CHINA, RIDE_BOW, RIDE_CUP,
    PERC_1, PERC_2, PERC_3, USUAL_DRUMS
};
#define USUAL_PADS \
    { 35, KICK_DRUM }, { 36, KICK_DRUM }, { 37, SIDE_STICK }, { 38, SNARE_DRUM }, { 39, CLAPS }, { 40, SNARE_DRUM }, \
    { 41, TOM_1 }, { 42, HAT_CLOSED }, { 43, TOM_2 }, { 44, HAT_PEDAL }, { 45, TOM_3 }, { 46, HAT_OPEN }, { 47, TOM_4 }, { 48, TOM_5 }, \
    { 49, CRASH_1 }, { 50, TOM_6 }, { 51, RIDE_BOW }, { 52, CHINA }, { 53, RIDE_CUP }, { 54, PERC_1 }, { 55, SPLASH }, { 56, PERC_2 }, \
    { 57, CRASH_2 }, { 58, PERC_3 }, { 59, RIDE_BOW }
/* The notes 60 to 81 are hand drums, bells, shakers and so on; a kit without them plays the nearest drum. */
#define NEAREST_PADS \
    { 60, TOM_6 }, { 61, TOM_5 }, { 62, TOM_4 }, { 63, TOM_4 }, { 64, TOM_3 }, { 65, TOM_5 }, { 66, TOM_2 }, { 67, PERC_2 }, { 68, PERC_2 }, \
    { 69, PERC_1 }, { 70, PERC_1 }, { 71, PERC_1 }, { 72, PERC_1 }, { 73, PERC_3 }, { 74, PERC_3 }, { 75, SIDE_STICK }, { 76, SIDE_STICK }, \
    { 77, SIDE_STICK }, { 78, TOM_4 }, { 79, TOM_1 }, { 80, RIDE_CUP }, { 81, RIDE_CUP }
static const pad_def usual_pads[] = { USUAL_PADS, NEAREST_PADS };

#endif
