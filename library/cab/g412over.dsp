// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Oversize 4x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Oversized closed four twelve: enormous low end under aggressive middle";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g412over";
declare tags "cab,4x12,closed,metal";

gl = library("guitar.lib");

trim = -0.8;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(68, 1.45)
    : gl.bell(92, 1.0, 2.0)
    : gl.bell(380, 0.7, 0.5)
    : gl.bell(1600, 1.4, 1.2)
    : gl.bell(2550, 1.3, 2.2)
    : gl.cone(14, 550, 6000, 6, 0.6, 17) : gl.lpq(4600, 1.15) : gl.top(2);
process = gl.cabinet(trim, 0, 4, 26, 34, 40, speaker);
