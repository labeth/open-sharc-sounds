// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Treble Booster";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Single germanium transistor with a tiny input capacitor: pushes an amp into singing treble and upper middle";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.treblebooster";
declare tags "boost,germanium,vintage";
declare helix_test "level=-28:-14";

gl = library("guitar.lib");

drive = hslider("[01]Boost[style:knob][tooltip:Output of the transistor]", 6, 0, 10, 0.1) / 10;
rng = hslider("[02]Range[style:knob][tooltip:Input capacitor: 0 is treble only, 10 is full range]", 2, 0, 10, 0.1) / 10;
heat = hslider("[03]Heat[style:knob][tooltip:Temperature of the germanium: more leakage, more asymmetry and softer treble]", 5, 0, 10, 0.1) / 10;
level = hslider("[04]Level[style:knob][unit:dB][tooltip:Output level into the amplifier]", 0, -24, 18, 0.5);

// Input: 5 nF into about 12k. The stage runs at a third of the supply, so it clips early towards
// saturation and late towards cut-off.
g = 3 + 22 * drive;
comp = gl.levelled(drive, -1.9, -27.6, 15.6);
process =
    gl.upX
    : gl.hpX(gl.span(2600, 70, rng))
    : gl.gainX(g)
    : gl.asymX(0.9 - 0.45 * heat, 1.8)
    : gl.lpX(12000 - 6500 * heat)
    : gl.dnX
    : gl.out(comp, level);
