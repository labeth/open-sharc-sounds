// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Dark Lead 4x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Closed four twelve with heavy-cone speakers: smooth, thick, singing";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g412lead";
declare tags "cab,4x12,closed,lead,dark";

gl = library("guitar.lib");

trim = -1.2;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(74, 1.25)
    : gl.bell(105, 1.0, 1.6)
    : gl.bell(380, 0.8, 0.8)
    : gl.bell(950, 1.0, 1.3)
    : gl.bell(2100, 1.1, 1.6)
    : gl.cone(13, 500, 5000, 6, 0.6, 18) : gl.lpq(4500, 1.0) : gl.top(18);
process = gl.cabinet(trim, 0, 4, 26, 31, 35, speaker);
