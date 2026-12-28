/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * The hand drums, bells, shakers and scrapers of the notes 60 to 81, for a kit that has them (kit.h). */
#ifndef HAND_DRUMS_H
#define HAND_DRUMS_H

#include "drums.h"

/* Two notes of one instrument, a short one and a long one, end each other. */
enum {
    BONGO_HIGH = USUAL_DRUMS, BONGO_LOW, CONGA_MUTE, CONGA_HIGH, CONGA_LOW, TIMBALE_HIGH, TIMBALE_LOW, AGOGO_HIGH, AGOGO_LOW,
    CABASA, MARACAS, WHISTLE_SHORT, WHISTLE_LONG, GUIRO_SHORT, GUIRO_LONG, WOOD_HIGH, WOOD_LOW, CUICA_MUTE, CUICA_OPEN,
    TRIANGLE_MUTE, TRIANGLE_OPEN
};

static const mode_def bongo_modes[MOST_MODES] = { { 415.0f, 0.16f, 0.9f, 0.0f }, { 662.0f, 0.1f, 0.4f, 0.0f }, { 871.0f, 0.07f, 0.35f, 0.0f }, { 1290.0f, 0.04f, 0.2f, 0.0f } };
static const mode_def conga_modes[MOST_MODES] = { { 228.0f, 0.36f, 1.0f, 0.0f }, { 365.0f, 0.2f, 0.4f, 0.0f }, { 476.0f, 0.13f, 0.25f, 0.0f }, { 705.0f, 0.07f, 0.15f, 0.0f } };
static const mode_def timbale_modes[MOST_MODES] = {
    { 335.0f, 0.4f, 0.8f, 0.0f }, { 533.0f, 0.3f, 0.5f, 0.0f }, { 787.0f, 0.26f, 0.45f, 0.0f }, { 1140.0f, 0.2f, 0.3f, 0.0f }, { 1710.0f, 0.15f, 0.25f, 0.0f }, { 2560.0f, 0.1f, 0.2f, 0.0f },
};
static const burst_def finger_bursts[MOST_BURSTS] = { { S_SLAP, 0.018f, 0.3f, 0.0f, 0.0f, 0.0f, 0.4f } };
static const burst_def slap_bursts[MOST_BURSTS] = { { S_SLAP, 0.03f, 0.9f, 0.0f, 0.0f, 0.0f, 0.3f } };
static const mode_def block_modes[MOST_MODES] = { { 1130.0f, 0.06f, 1.1f, 0.0f }, { 2620.0f, 0.03f, 0.7f, 0.0f } };
static const mode_def triangle_modes[MOST_MODES] = {
    { 1240.0f, 2.6f, 0.04f, 0.0f }, { 3120.0f, 2.4f, 0.16f, 0.0f }, { 5270.0f, 1.9f, 0.3f, 0.0f }, { 6910.0f, 1.5f, 0.16f, 0.0f }, { 8390.0f, 1.2f, 0.25f, 0.0f }, { 11200.0f, 0.8f, 0.14f, 0.0f },
};
static const burst_def cabasa_bursts[MOST_BURSTS] = { { S_BEADS, 0.12f, 1.6f, 0.0f, 14.0f, 0.0f, 0.0f } };
static const burst_def maracas_bursts[MOST_BURSTS] = { { S_BEADS, 0.05f, 1.3f, 0.0f, 1.0f, 0.0f, 0.0f } };
static const burst_def guiro_bursts[MOST_BURSTS] = { { S_SCRAPE, 0.7f, 3.4f, 0.0f, 3.0f, 0.0f, 0.0f } };
static const tone_def whistle_tones[MOST_TONES] = { { 2350.0f, 0.0f, 0.1f, 0.9f, 0.22f, 0.0f, 0.0f }, { 2377.0f, 0.0f, 0.1f, 0.9f, 0.16f, 0.0f, 0.0f } };
static const tone_def cuica_mute_tones[MOST_TONES] = { { 330.0f, 0.7f, 0.2f, 0.2f, 0.6f, 1.0f, 0.3f } };
static const tone_def cuica_open_tones[MOST_TONES] = { { 560.0f, -0.4f, 0.3f, 0.5f, 0.6f, 1.0f, 0.35f } };

#define HAND_DRUM(side, size, lasts, stick, ...) \
    { PERC, side, __VA_ARGS__, .pitch = size, .length = lasts, .level = 1.0f, .contact = stick }
#define DRUM(which) (1u + (which))
#define HAND_DRUMS \
    [BONGO_HIGH] = HAND_DRUM(-1.0f, 1.0f, 1.0f, 1.2f, MODES_OF(bongo_modes), BURSTS_OF(finger_bursts)), \
    [BONGO_LOW] = HAND_DRUM(-2.0f, 0.735f, 1.25f, 1.4f, MODES_OF(bongo_modes), BURSTS_OF(finger_bursts)), \
    [CONGA_MUTE] = HAND_DRUM(2.0f, 1.15f, 0.18f, 1.2f, MODES_OF(conga_modes), BURSTS_OF(slap_bursts)), \
    [CONGA_HIGH] = HAND_DRUM(2.0f, 1.0f, 1.0f, 1.8f, MODES_OF(conga_modes), BURSTS_OF(finger_bursts)), \
    [CONGA_LOW] = HAND_DRUM(4.0f, 0.737f, 1.25f, 2.0f, MODES_OF(conga_modes), BURSTS_OF(finger_bursts)), \
    [TIMBALE_HIGH] = HAND_DRUM(5.0f, 1.0f, 1.0f, 0.6f, MODES_OF(timbale_modes), BURSTS_OF(finger_bursts)), \
    [TIMBALE_LOW] = HAND_DRUM(7.0f, 0.71f, 1.2f, 0.7f, MODES_OF(timbale_modes), BURSTS_OF(finger_bursts)), \
    [AGOGO_HIGH] = HAND_DRUM(3.0f, 1.01f, 1.1f, 0.3f, MODES_OF(agogo_modes)), \
    [AGOGO_LOW] = HAND_DRUM(3.0f, 0.76f, 1.25f, 0.3f, MODES_OF(agogo_modes)), \
    [CABASA] = HAND_DRUM(6.0f, 1.0f, 1.0f, 0.0f, BURSTS_OF(cabasa_bursts)), \
    [MARACAS] = HAND_DRUM(8.0f, 1.0f, 1.0f, 0.0f, BURSTS_OF(maracas_bursts)), \
    [WHISTLE_SHORT] = HAND_DRUM(4.0f, 1.0f, 0.22f, 0.0f, TONES_OF(whistle_tones), .stops = DRUM(WHISTLE_LONG)), \
    [WHISTLE_LONG] = HAND_DRUM(4.0f, 1.0f, 1.0f, 0.0f, TONES_OF(whistle_tones), .stops = DRUM(WHISTLE_SHORT)), \
    [GUIRO_SHORT] = HAND_DRUM(1.0f, 1.0f, 0.2f, 0.0f, BURSTS_OF(guiro_bursts), .stops = DRUM(GUIRO_LONG)), \
    [GUIRO_LONG] = HAND_DRUM(1.0f, 1.0f, 1.0f, 0.0f, BURSTS_OF(guiro_bursts), .stops = DRUM(GUIRO_SHORT)), \
    [WOOD_HIGH] = HAND_DRUM(5.0f, 1.0f, 1.0f, 0.3f, MODES_OF(block_modes)), \
    [WOOD_LOW] = HAND_DRUM(5.0f, 0.72f, 1.2f, 0.4f, MODES_OF(block_modes)), \
    [CUICA_MUTE] = HAND_DRUM(-2.0f, 1.0f, 1.0f, 0.0f, TONES_OF(cuica_mute_tones), .stops = DRUM(CUICA_OPEN)), \
    [CUICA_OPEN] = HAND_DRUM(-2.0f, 1.0f, 1.0f, 0.0f, TONES_OF(cuica_open_tones), .stops = DRUM(CUICA_MUTE)), \
    [TRIANGLE_MUTE] = HAND_DRUM(7.0f, 1.0f, 0.05f, 0.03f, MODES_OF(triangle_modes), .stops = DRUM(TRIANGLE_OPEN)), \
    [TRIANGLE_OPEN] = HAND_DRUM(7.0f, 1.0f, 1.0f, 0.03f, MODES_OF(triangle_modes), .stops = DRUM(TRIANGLE_MUTE)),

static const pad_def hand_pads[] = {
    USUAL_PADS,
    { 60, BONGO_HIGH }, { 61, BONGO_LOW }, { 62, CONGA_MUTE }, { 63, CONGA_HIGH }, { 64, CONGA_LOW }, { 65, TIMBALE_HIGH }, { 66, TIMBALE_LOW },
    { 67, AGOGO_HIGH }, { 68, AGOGO_LOW }, { 69, CABASA }, { 70, MARACAS }, { 71, WHISTLE_SHORT }, { 72, WHISTLE_LONG }, { 73, GUIRO_SHORT },
    { 74, GUIRO_LONG }, { 75, SIDE_STICK }, { 76, WOOD_HIGH }, { 77, WOOD_LOW }, { 78, CUICA_MUTE }, { 79, CUICA_OPEN }, { 80, TRIANGLE_MUTE },
    { 81, TRIANGLE_OPEN },
};

#endif
