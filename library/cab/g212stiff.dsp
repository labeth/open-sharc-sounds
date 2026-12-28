// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Stiff 2x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Stiff, bright pair for clean sounds";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g212stiff";
declare tags "cab,2x12,open,clean";

gl = library("guitar.lib");

trim = 1.7;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(90, 0.9)
    : gl.bell(140, 1.0, 1.2)
    : gl.bell(500, 0.7, 0.8)
    : gl.bell(3600, 0.9, 1.9)
    : gl.cone(10, 900, 8000, 4, 0.45, 7) : gl.lpq(6800, 0.9) : gl.top(13)
    : gl.openback(gl.openBackKnob(9, 4));
process = gl.cabinet(trim, 0, 4, 25, 33, 40, speaker);
