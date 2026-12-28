/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Lo-Fi";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Coarse steps, rolled-off treble and a worn desk: dusty beats";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.lofi";
 * declare events "note_on";
 * declare tags "kit,lo-fi,hip hop,vintage";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_CRUSHED, [SNARE_DRUM] = SNARE_CRUSHED, [SIDE_STICK] = STICK_WOOD, [CLAPS] = FINGER_SNAP,
    HATS(hat_dark_bursts, 1.7f), TOMS_DRY, CRASHES_STATIC, RIDES(1.15f, 0.5f, 1.0f),
    [PERC_1] = SHAKER, [PERC_2] = COWBELL_BAR, [PERC_3] = BLIP,
};

static const kit_def kit = { .level = 0.436f, .drive = 1.1f, .dull = 5500.0f };

#define PADS usual_pads
#define KICK_CLICK 4.0f
#define SNARE_SNAP 4.0f
#define HAT_TONE 2.0f
#include "kit.h"
