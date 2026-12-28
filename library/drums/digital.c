/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Digital Kit";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Frequency-modulated drums and metal: early digital pop and electro";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.digital";
 * declare events "note_on";
 * declare tags "kit,digital,fm,electro";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_FM, [SNARE_DRUM] = SNARE_FM, [SIDE_STICK] = STICK_ANALOG, [CLAPS] = FINGER_SNAP,
    HATS(hat_digital_bursts, 1.4f), TOMS_FM, CRASHES_STATIC, RIDES_BELL,
    [PERC_1] = AGOGO, [PERC_2] = COWBELL, [PERC_3] = BLIP,
};

static const kit_def kit = { .level = 0.539f };

#define PADS usual_pads
#define KICK_CLICK 4.0f
#define SNARE_SNAP 6.0f
#define HAT_TONE 4.0f
#include "kit.h"
