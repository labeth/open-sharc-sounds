/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Industrial";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Overdriven kicks, torn snares and struck metal";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.industrial";
 * declare events "note_on";
 * declare tags "kit,industrial,distorted,electronic";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_HARD, [SNARE_DRUM] = SNARE_HARD, [SIDE_STICK] = STICK_ANALOG, [CLAPS] = CLAP_ANALOG,
    HATS(hat_digital_bursts, 1.4f), TOMS_SWEEP, CRASHES_SQUARE, RIDES_BELL,
    [PERC_1] = AGOGO, [PERC_2] = COWBELL, [PERC_3] = VIBRASLAP,
};

static const kit_def kit = { .level = 0.173f, .drive = 1.8f };

#define PADS usual_pads
#define KICK_CLICK 5.0f
#define SNARE_SNAP 5.0f
#define HAT_TONE 6.0f
#include "kit.h"
