// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Alnico 2x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Open-back pair of alnico twelves: bell-like";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g212alnico";
declare tags "cab,2x12,open,alnico";

gl = library("guitar.lib");

trim = 1.2;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(80, 0.9)
    : gl.bell(110, 1.0, 1.35)
    : gl.bell(360, 0.7, 0.8)
    : gl.bell(1700, 1.3, 1.3)
    : gl.bell(3100, 1.0, 2.0)
    : gl.cone(11, 750, 7500, 5, 0.6, 4) : gl.lpq(6000, 1.0) : gl.top(46)
    : gl.openback(gl.openBackKnob(9, 5));
process = gl.cabinet(trim, 0, 4, 26, 33, 40, speaker);
