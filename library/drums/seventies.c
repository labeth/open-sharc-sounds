/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 *
 * declare name "Dry Seventies";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Damped skins, dark hats and a short room: soul and slow funk";
 * declare helix_class "drums";
 * declare helix_module "org.openhelix.drums.seventies";
 * declare events "note_on";
 * declare tags "acoustic,kit,vintage,dry";
 */
#include "drums.h"

static const drum_def drums_of_kit[] = {
    [KICK_DRUM] = KICK_DRY, [SNARE_DRUM] = SNARE_DRY, [SIDE_STICK] = STICK_WOOD, [CLAPS] = CLAP_HANDS,
    HATS(hat_dark_bursts, 1.4f), TOMS_DRY, CRASHES(1.12f, 0.6f, 0.9f), RIDES(1.15f, 0.6f, 1.0f),
    [PERC_1] = TAMBOURINE, [PERC_2] = COWBELL_BAR, [PERC_3] = SHAKER,
};

static const kit_def kit = { .level = 0.654f, .drive = 1.2f };

#define PADS usual_pads
#define KICK_CLICK 3.0f
#define SNARE_SNAP 3.0f
#define HAT_TONE 3.0f
#include "kit.h"
