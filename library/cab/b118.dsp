// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Bass 1x18 Deep";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Folded eighteen: slow, vast, for dub and drones";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.b118";
declare tags "cab,bass,1x18,dub";

gl = library("guitar.lib");

trim = 5.7;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker = gl.hpq(36, 1.1) : gl.bell(55, 0.8, 2.0) : gl.bell(250, 0.7, 0.8) : gl.bell(900, 1.0, 1.3)
    : gl.cone(9, 300, 2600, 5, 0.6, 24) : gl.lpq(1900, 0.9) : gl.lpq(3200, 0.7);
process = gl.cabinet(trim, 3, 15, 38, 0, 50, speaker);
