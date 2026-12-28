// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Closed 2x12 Modern";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Oversized closed pair with modern ceramic speakers: tight and deep";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g212closed";
declare tags "cab,2x12,closed,modern";

gl = library("guitar.lib");

trim = 0.3;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(82, 1.3)
    : gl.bell(115, 1.1, 1.45)
    : gl.bell(430, 0.7, 0.62)
    : gl.bell(1500, 1.3, 1.2)
    : gl.bell(2500, 1.2, 1.9)
    : gl.cone(12, 600, 6000, 6, 0.6, 6) : gl.lpq(4900, 1.05) : gl.top(9);
process = gl.cabinet(trim, 0, 4, 26, 34, 35, speaker);
