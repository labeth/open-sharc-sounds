/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Club Analog";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Punching kick, wide noise snare and bright hats for the dance floor";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.clubanalog";
 * declare events "note_on";
 * declare tags "analogue,kit,house,techno";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_CLUB, [SNARE_DRUM] = SNARE_CLUB, [SIDE_STICK] = STICK_ANALOG, [CLAPS] = CLAP_ANALOG,
    HATS(hat_metal_bursts, 1.1f), TOMS_SWEEP, CRASHES_STATIC, RIDES_SQUARE,
    [PERC_1] = SHAKER, [PERC_2] = COWBELL, [PERC_3] = PERC_CLAVE,
};

static const kit_def kit = { .level = 0.333f, .drive = 1.4f };

#define PADS usual_pads
#define KICK_CLICK 4.0f
#define SNARE_SNAP 5.0f
#define HAT_TONE 7.0f
#include "kit.h"
