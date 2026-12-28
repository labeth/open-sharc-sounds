// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Ported Bass 1x15";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Ported single fifteen: a round thump";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.b115";
declare tags "cab,bass,1x15,vintage";

gl = library("guitar.lib");

trim = 3.1;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(46, 1.1)
    : gl.bell(75, 0.9, 1.7)
    : gl.bell(420, 0.7, 0.65)
    : gl.bell(1500, 1.0, 1.4)
    : gl.cone(10, 400, 4000, 5, 0.6, 20) : gl.lpq(2900, 0.9) : gl.top(20);
process = gl.cabinet(trim, 3, 8, 33, 0, 40, speaker);
