/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Latin Percussion";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Hand drums, bells and scrapers in place of a drum set";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.latin";
 * declare events "note_on";
 * declare tags "kit,percussion,latin,hands";
 */
#include "drums.h"
#include "hand-drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_SOFT, [SNARE_DRUM] = SNARE_HAND, [SIDE_STICK] = STICK_CLAVE, [CLAPS] = CLAP_HANDS,
    HATS(hat_shaker_bursts, 1.4f), TOMS_HAND, CRASHES(1.12f, 0.6f, 0.9f), RIDES_BELL,
    [PERC_1] = TAMBOURINE, [PERC_2] = COWBELL_BAR, [PERC_3] = VIBRASLAP,
    HAND_DRUMS
};

static const kit_def kit = { .level = 0.536f };

#define PADS hand_pads
#define KICK_CLICK 3.0f
#define SNARE_SNAP 4.0f
#define HAT_TONE 4.0f
#include "kit.h"
