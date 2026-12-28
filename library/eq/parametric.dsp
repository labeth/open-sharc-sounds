// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Parametric EQ";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Stereo equaliser: two shelves, two sweepable bells and both cuts. Bands on the same frequency add up: turn Level down then";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.parametric";
declare tags "eq,parametric,stereo,studio";

gl = library("guitar.lib");

g1 = hslider("[01]Low Gain[style:knob][unit:dB][tooltip:Low shelf]", 0, -15, 15, 0.5);
f1 = hslider("[02]Low Freq[style:knob][unit:Hz][scale:log][tooltip:Corner of the low shelf]", 110, 30, 500, 1);
g2 = hslider("[03]Mid 1 Gain[style:knob][unit:dB][tooltip:First bell]", 0, -15, 15, 0.5);
f2 = hslider("[04]Mid 1 Freq[style:knob][unit:Hz][scale:log][tooltip:Centre of the first bell]", 400, 80, 2000, 1);
g3 = hslider("[05]Mid 2 Gain[style:knob][unit:dB][tooltip:Second bell]", 0, -15, 15, 0.5);
f3 = hslider("[06]Mid 2 Freq[style:knob][unit:Hz][scale:log][tooltip:Centre of the second bell]", 1500, 300, 8000, 10);
g4 = hslider("[07]High Gain[style:knob][unit:dB][tooltip:High shelf]", 0, -15, 15, 0.5);
f4 = hslider("[08]High Freq[style:knob][unit:Hz][scale:log][tooltip:Corner of the high shelf]", 5000, 1000, 14000, 10);
q2 = hslider("[09]Mid 1 Q[style:knob][unit:Q][scale:log][tooltip:Width of the first bell]", 1, 0.3, 8, 0.1);
q3 = hslider("[10]Mid 2 Q[style:knob][unit:Q][scale:log][tooltip:Width of the second bell]", 1, 0.3, 8, 0.1);
locut = hslider("[11]Low Cut[style:knob][unit:Hz][scale:log][tooltip:Second order high-pass]", 20, 20, 500, 1);
hicut = hslider("[12]High Cut[style:knob][unit:Hz][scale:log][tooltip:Second order low-pass]", 18000, 1000, 18000, 10);
level = hslider("[13]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

// "Bands that can be moved": each makes a range louder or quieter; you choose where and how wide.
ch =
    gl.hpq(locut, 0.7)
    : gl.loshelf(f1, 0.7, gl.db(g1))
    : gl.belldb(f2, q2, g2)
    : gl.belldb(f3, q3, g3)
    : gl.hishelf(f4, 0.7, gl.db(g4))
    : gl.lpq(hicut, 0.7)
    : *(gl.db(level));
process = ch, ch;
