// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Alnico 1x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Open single twelve with an alnico cone: chiming upper middle, soft bass";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g112alnico";
declare tags "cab,1x12,open,alnico";

gl = library("guitar.lib");

trim = 1.7;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(85, 0.8)
    : gl.bell(120, 1.0, 1.2)
    : gl.bell(380, 0.7, 0.8)
    : gl.bell(1900, 1.2, 1.35)
    : gl.bell(3300, 1.0, 2.0)
    : gl.cone(11, 800, 7500, 5, 0.6, 3) : gl.lpq(6200, 0.95) : gl.top(49)
    : gl.openback(gl.openBackKnob(9, 5));
process = gl.cabinet(trim, 0, 4, 26, 0, 35, speaker);
