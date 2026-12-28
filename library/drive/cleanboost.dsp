// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Clean Boost";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Linear boost with bass and treble shelves; it only bends when it reaches the supply rails";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.cleanboost";
declare tags "boost,clean,utility";
declare helix_test "level=-26:-12,peak=22";

gl = library("guitar.lib");

boost = hslider("[01]Boost[style:knob][unit:dB][tooltip:Gain]", 4, 0, 24, 0.5);
bass = hslider("[02]Bass[style:knob][unit:dB][tooltip:Low shelf at 120 Hz]", 0, -12, 12, 0.5);
treb = hslider("[03]Treble[style:knob][unit:dB][tooltip:High shelf at 2.5 kHz]", 0, -12, 12, 0.5);
rail = nentry("[04]Headroom[style:menu{'9 V':0;'18 V':1}][tooltip:Supply voltage: where the boost starts to clip]", 1, 0, 1, 1);

lim = 1.5 * (1 + rail);
process =
    gl.loshelf(120, 0.7, gl.db(bass))
    : gl.hishelf(2500, 0.7, gl.db(treb))
    : gl.upX
    : gl.gainX(gl.db(boost))
    : gl.asymX(lim, lim * 1.1)
    : gl.dnX
    : gl.dcblock;
