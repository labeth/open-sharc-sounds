// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Open 1x12 Clean";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Open-back single twelve with a smooth ceramic speaker";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g112open";
declare tags "cab,1x12,open";

gl = library("guitar.lib");

trim = 1.2;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(95, 0.9)
    : gl.bell(130, 1.0, 1.35)
    : gl.bell(420, 0.8, 0.75)
    : gl.bell(2700, 1.0, 1.7)
    : gl.bell(4200, 2, 1.35)
    : gl.cone(10, 700, 6500, 5, 0.55, 1) : gl.lpq(5600, 0.95) : gl.top(1)
    : gl.openback(gl.openBackKnob(9, 6));
process = gl.cabinet(trim, 0, 4, 26, 0, 35, speaker);
