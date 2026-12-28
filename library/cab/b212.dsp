// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Bass 2x12 Light";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Light ported two twelve: warm and quick";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.b212";
declare tags "cab,bass,2x12,modern";

gl = library("guitar.lib");

trim = 3.6;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(50, 1.0)
    : gl.bell(80, 0.9, 1.5)
    : gl.bell(400, 0.7, 0.75)
    : gl.bell(1800, 1.0, 1.5)
    : gl.cone(11, 550, 4500, 5, 0.5, 23) : gl.lpq(3800, 0.9) : gl.top(23);
process = gl.cabinet(trim, 4, 8, 26, 32, 40, speaker);
