// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Forward 4x12";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Closed four twelve with loud ceramic speakers: a strong peak at 2.5 kHz";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.g412forward";
declare tags "cab,4x12,closed,rock,metal";

gl = library("guitar.lib");

trim = -0.3;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
speaker =
    gl.hpq(75, 1.3)
    : gl.bell(108, 1.1, 1.7)
    : gl.bell(430, 0.7, 0.55)
    : gl.bell(1500, 1.4, 1.2)
    : gl.bell(2450, 1.3, 2.4)
    : gl.cone(14, 600, 6000, 6, 0.6, 15) : gl.lpq(4700, 1.15) : gl.top(15);
process = gl.cabinet(trim, 0, 4, 26, 31, 35, speaker);
