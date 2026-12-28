/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Brush Kit";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Soft skins and brushes for quiet songs and jazz";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.brush";
 * declare events "note_on";
 * declare tags "acoustic,kit,jazz,brush";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_SOFT, [SNARE_DRUM] = SNARE_BRUSH, [SIDE_STICK] = STICK_WOOD, [CLAPS] = FINGER_SNAP,
    HATS(hat_thin_bursts, 1.4f), TOMS_JAZZ, CRASHES(0.8f, 1.35f, 0.8f), RIDES(0.8f, 1.3f, 1.2f),
    [PERC_1] = SHAKER, [PERC_2] = COWBELL_BAR, [PERC_3] = TAMBOURINE,
};

static const kit_def kit = { .level = 0.567f };

#define PADS usual_pads
#define KICK_CLICK 2.0f
#define SNARE_SNAP 5.0f
#define HAT_TONE 3.0f
#include "kit.h"
