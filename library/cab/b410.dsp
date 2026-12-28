// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Bass 4x10 Horn";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Tight ported four ten with a level control for its horn";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.b410";
declare tags "cab,bass,4x10,modern";

gl = library("guitar.lib");

horn = hslider("[09]Horn[style:knob][tooltip:Level of the high-frequency horn above 3.5 kHz]", 3, 0, 10, 0.1) / 10;
trim = 3.4;
woofers =
    gl.hpq(52, 1.0)
    : gl.bell(85, 0.9, 1.5)
    : gl.bell(450, 0.7, 0.75)
    : gl.bell(2200, 1.0, 1.7)
    : gl.cone(11, 700, 5000, 5, 0.5, 21) : gl.lpq(4300, 0.9) : gl.lpq(6500, 0.7);
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
// The horn joins behind the woofers' crossover.
// The horn has the opposite polarity: with the same one the two cancel each other from 2 to 4 kHz.
speaker = _ <: (woofers, (gl.hpq(3500, 0.7) : *(-2.0 * horn))) :> _;
process = gl.cabinet(trim, 4, 8, 21, 28, 40, speaker);
