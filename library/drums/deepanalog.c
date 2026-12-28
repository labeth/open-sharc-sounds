/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Deep Analog";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Long sine kicks, noise snares and square-wave cymbals of early drum machines";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.deepanalog";
 * declare events "note_on";
 * declare tags "analogue,kit,electronic,hip hop";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_DEEP, [SNARE_DRUM] = SNARE_ANALOG, [SIDE_STICK] = STICK_ANALOG, [CLAPS] = CLAP_ANALOG,
    HATS(hat_metal_bursts, 1.1f), TOMS_ANALOG, CRASHES_SQUARE, RIDES_SQUARE,
    [PERC_1] = SHAKER, [PERC_2] = COWBELL, [PERC_3] = PERC_CLAVE,
};

static const kit_def kit = { .level = 0.495f };

#define PADS usual_pads
#define KICK_CLICK 3.0f
#define SNARE_SNAP 5.0f
#define HAT_TONE 5.0f
#include "kit.h"
