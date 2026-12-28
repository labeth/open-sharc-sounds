/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Studio Kit";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Natural drums in a treated room: a kit for most songs";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.studio";
 * declare events "note_on";
 * declare tags "acoustic,kit,rock,pop";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_WOOD, [SNARE_DRUM] = SNARE_WOOD, [SIDE_STICK] = STICK_WOOD, [CLAPS] = CLAP_HANDS,
    HATS(hat_plate_bursts, 1.4f), TOMS_WOOD, CRASHES(1.0f, 1.0f, 1.0f), RIDES(1.0f, 1.0f, 1.0f),
    [PERC_1] = TAMBOURINE, [PERC_2] = COWBELL_BAR, [PERC_3] = VIBRASLAP,
};

static const kit_def kit = { .level = 0.513f };

#define PADS usual_pads
#define KICK_CLICK 4.0f
#define SNARE_SNAP 5.0f
#define HAT_TONE 5.0f
#include "kit.h"
