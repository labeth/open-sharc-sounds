// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Pocket 1x8";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Tiny practice amplifier: boxy, honking, charming through a loud mix";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g18pocket";
declare tags "cab,1x8,open,small,lo-fi";

gl = library("guitar.lib");

trim = -4.9;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(150, 1.4)
    : gl.bell(230, 1.4, 1.6)
    : gl.bell(900, 0.9, 2.35)
    : gl.bell(3600, 1, 2)
    : gl.cone(8, 1100, 8000, 5, 0.7, 12) : gl.lpq(8500, 0.9) : gl.top(52)
    : gl.openback(gl.openBackKnob(9, 6));
process = gl.cabinet(trim, 0, 4, 16, 0, 20, speaker);
