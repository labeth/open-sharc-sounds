// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Clear 4x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Closed four twelve with stiff cones: clear, tight, slightly hollow";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g412clear";
declare tags "cab,4x12,closed,rock";

gl = library("guitar.lib");

trim = 3.0;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(80, 1.0)
    : gl.bell(118, 1.1, 1.15)
    : gl.bell(520, 0.6, 0.5)
    : gl.bell(3100, 1.0, 1.7)
    : gl.bell(4300, 2, 1.3)
    : gl.cone(13, 700, 6800, 5, 0.55, 16) : gl.lpq(5400, 0.9) : gl.top(36);
process = gl.cabinet(trim, 0, 4, 26, 31, 35, speaker);
