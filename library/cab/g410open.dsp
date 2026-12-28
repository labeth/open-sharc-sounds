// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Open 4x10";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Four alnico tens in an open box: punch and shimmer with a big throat";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g410open";
declare tags "cab,4x10,open,vintage";

gl = library("guitar.lib");

trim = -2.1;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(78, 1.0)
    : gl.bell(125, 0.9, 2)
    : gl.bell(560, 0.8, 0.75)
    : gl.bell(3500, 0.85, 2.5)
    : gl.cone(12, 800, 7500, 5, 0.6, 10) : gl.lpq(6000, 0.95) : gl.top(25)
    : gl.openback(gl.openBackKnob(9, 5));
process = gl.cabinet(trim, 0, 4, 21, 28, 40, speaker);
