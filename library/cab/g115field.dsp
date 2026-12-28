// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Open 1x15";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Single fifteen in an open box: broad, dark, airy";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g115field";
declare tags "cab,1x15,open,blues";

gl = library("guitar.lib");

trim = 1.5;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(65, 0.9)
    : gl.bell(95, 1.0, 1.5)
    : gl.bell(350, 0.8, 0.85)
    : gl.bell(1700, 1.0, 1.5)
    : gl.cone(12, 500, 5000, 5, 0.6, 11) : gl.lpq(4300, 0.95) : gl.top(11)
    : gl.openback(gl.openBackKnob(9, 5));
process = gl.cabinet(trim, 0, 4, 33, 0, 40, speaker);
