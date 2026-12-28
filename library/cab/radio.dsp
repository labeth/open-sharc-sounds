// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Transistor Radio";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Three-inch speaker in a plastic case: telephone range, rattly";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.radio";
declare tags "cab,lo-fi,effect,radio";

gl = library("guitar.lib");

trim = 0.2;
// "Speaker": the paper cone in its box. It has humps and gaps of its own, and hardly any top.
// The small cone runs into its limit with every loud note.
speaker = *(3.5) : gl.soft1 : *(1 / 3.5) : gl.hpq(330, 1.8) : gl.bell(520, 2, 1.8) : gl.bell(1500, 1.2, 1.7) : gl.bell(3000, 2, 1.6)
    : gl.cone(10, 900, 6500, 9, 0.9, 25) : gl.lpq(5200, 0.9);
process = gl.cabinet(trim, 5, 4, 7, 0, 5, speaker);
