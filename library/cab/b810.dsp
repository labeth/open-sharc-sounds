// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Sealed Bass 8x10";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Sealed eight ten: the hard, tight punch of loud rock bass";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.b810";
declare tags "cab,bass,8x10,rock";

gl = library("guitar.lib");

trim = 2.5;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(58, 0.95)
    : gl.bell(100, 1.0, 1.7)
    : gl.bell(330, 0.7, 0.65)
    : gl.bell(900, 1.1, 1.25)
    : gl.bell(2000, 1.0, 1.9)
    : gl.cone(13, 600, 4800, 6, 0.6, 22) : gl.lpq(3600, 1.0) : gl.top(28);
process = gl.cabinet(trim, 3, 6, 21, 27, 60, speaker);
