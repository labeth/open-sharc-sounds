// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-811
declare name "Full-Range Monitor";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two-way monitor: nearly flat, for direct sounds, acoustic guitar and synthesizers";
declare helix_class "cab";
declare helix_module "org.openhelix.cab.fullrange";
declare tags "cab,flat,monitor,acoustic";

gl = library("guitar.lib");

trim = 4.0;
// "Speaker": a small cone in a box, made to be even from the bottom to the top.
// A 13 cm woofer beams from 4.6 kHz; the shelf makes the default position flat again.
speaker =
    gl.hpq(48, 0.75)
    : gl.bell(80, 1, 1.1)
    : gl.bell(3500, 1.2, 1.06)
    : gl.hishelf(4615, 0.6, gl.db(3.9))
    : gl.cone(8, 900, 9000, 4, 0.12, 26);
process = gl.cabinet(trim, 5, 50, 13, 0, 100, speaker);
