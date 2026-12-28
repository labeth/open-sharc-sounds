// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Nasal 1x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Small open box with a light cone that breaks up early: nasal";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g112nasal";
declare tags "cab,1x12,open,lo-fi,vintage";

gl = library("guitar.lib");

trim = -1.9;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(125, 1.2)
    : gl.bell(200, 1.3, 1.5)
    : gl.bell(1100, 1.0, 1.8)
    : gl.bell(2600, 1.3, 1.4)
    : gl.cone(11, 700, 5500, 7, 0.85, 13) : gl.lpq(4900, 1.0) : gl.top(13)
    : gl.openback(gl.openBackKnob(9, 7));
process = gl.cabinet(trim, 0, 4, 25, 0, 28, speaker);
