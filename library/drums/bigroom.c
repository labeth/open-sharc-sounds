/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Big Room";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Loud drums in a hall: long skins and a bloom of air behind them";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.bigroom";
 * declare events "note_on";
 * declare tags "acoustic,kit,rock,room";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_ROOM, [SNARE_DRUM] = SNARE_ROOM, [SIDE_STICK] = STICK_WOOD, [CLAPS] = CLAP_HANDS,
    HATS(hat_plate_bursts, 1.4f), TOMS_WOOD, CRASHES(0.94f, 1.15f, 1.0f), RIDES(0.95f, 1.1f, 1.0f),
    [PERC_1] = TAMBOURINE, [PERC_2] = COWBELL_BAR, [PERC_3] = VIBRASLAP,
};

static const kit_def kit = { .level = 0.559f, .drive = 0.9f, .room = 0.24f };

#define PADS usual_pads
#define KICK_CLICK 6.0f
#define SNARE_SNAP 6.0f
#define HAT_TONE 6.0f
#include "kit.h"
