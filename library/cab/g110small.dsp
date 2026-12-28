// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Practice 1x10";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Small open combo with one ten: midrange bark, little bass";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g110small";
declare tags "cab,1x10,open,small";

gl = library("guitar.lib");

trim = 0.4;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(115, 1.0)
    : gl.bell(170, 1.2, 1.1)
    : gl.bell(700, 0.8, 1.2)
    : gl.bell(2800, 1.1, 3.2)
    : gl.cone(9, 900, 7500, 5, 0.6, 8) : gl.lpq(6000, 0.9) : gl.top(5)
    : gl.openback(gl.openBackKnob(9, 6));
process = gl.cabinet(trim, 0, 4, 21, 0, 28, speaker);
