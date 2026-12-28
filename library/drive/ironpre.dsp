// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Iron Preamp";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Studio preamplifier with input and output transformers: subtle weight and glue, or audible iron when driven";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.ironpre";
declare tags "preamp,clean,warm,studio";

gl = library("guitar.lib");

drive = hslider("[01]Drive[style:knob][tooltip:Level through the electronics, compensated at the output]", 6, 0, 10, 0.1) / 10;
iron = hslider("[02]Iron[style:knob][tooltip:Saturation of the transformers at low frequencies]", 6, 0, 10, 0.1) / 10;
air = hslider("[03]Air[style:knob][unit:dB][tooltip:Shelf above 9 kHz]", 3, 0, 6, 0.5);
level = gl.levelKnob(4);

// The core saturates on flux, the integral of the voltage: only the bass distorts and tightens.
g = 1 + 9 * drive * drive;
comp = gl.levelled(drive, 2.5, -21.9, 3.1);
process =
    *(g)
    : gl.trafo(18, 0.2 + iron)
    : gl.upX
    : gl.asymX(1.6, 2.1)
    : gl.dnX
    : gl.trafo(12, iron)
    : gl.bell(75, 0.8, 1 + 1.2 * iron)
    : gl.hishelf(9000, 0.7, gl.db(air))
    : gl.out(comp, level);
