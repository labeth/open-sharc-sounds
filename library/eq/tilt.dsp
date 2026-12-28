// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Tilt";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "One knob from dark to bright around a movable pivot, stereo";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.tilt";
declare tags "eq,tilt,stereo,simple";
declare helix_test "level=-30:-18";

gl = library("guitar.lib");

t = hslider("[01]Tilt[style:knob][tooltip:Left is darker, right is brighter; the pivot stays]", 0, -10, 10, 0.1);
f = hslider("[02]Pivot[style:knob][unit:Hz][scale:log][tooltip:Frequency that does not change]", 800, 200, 3000, 10);
level = hslider("[03]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

// "Tilt": makes the top louder and the bottom quieter, or the other way round.
// The shelf of a first order filter crosses 0 dB at its corner times its low gain.
ch = gl.lo1(f * gl.db(t), gl.db(0 - t), gl.db(t)) : *(gl.db(level));
process = ch, ch;
