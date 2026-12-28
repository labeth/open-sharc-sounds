// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Woody 4x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Closed four twelve with light cones: woody, creamy middle";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g412woody";
declare tags "cab,4x12,closed,rock";

gl = library("guitar.lib");

trim = -0.4;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(78, 1.25)
    : gl.bell(112, 1.1, 1.6)
    : gl.bell(400, 0.7, 0.65)
    : gl.bell(1300, 1.2, 1.35)
    : gl.bell(2700, 1.1, 1.65)
    : gl.cone(14, 550, 6200, 6, 0.65, 14) : gl.lpq(4900, 1.0) : gl.top(14);
process = gl.cabinet(trim, 0, 4, 26, 31, 35, speaker);
