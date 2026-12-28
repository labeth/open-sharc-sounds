// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Notch Distortion";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Transistor booster into an op-amp clipper and a scooped tilt tone control: bright, cutting, classic";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.notch";
declare tags "distortion,scooped,punk";

gl = library("guitar.lib");

drive = hslider("[01]Distortion[style:knob][tooltip:Gain into the clipping stage]", 5, 0, 10, 0.1) / 10;
tone = hslider("[02]Tone[style:knob][tooltip:Tilt between a low-pass and a high-pass with a dip at 500 Hz between them]", 4, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
fat = hslider("[04]Mids[style:knob][tooltip:Fills the dip of the tone control]", 3, 0, 10, 0.1) / 10;

// "Booster": makes the sound much stronger before it is bent, and rounds its tops.
boost = gl.hpX(33) : gl.gainX(8) : gl.asymX(1.8, 3.2) : gl.hpX(70);
// "Distortion": pushes the sound against a ceiling. The gain is set here.
clip =
    gl.loX(90, 0.6, 1)
    : gl.gainX(0.5 + 9 * gl.taper(drive))
    : gl.lpX(7200)
    : gl.softlimX(0.55);
// "Tone": moves between dark and bright, with a dip in the middle.
tilt(x) = (1 - tone) * gl.lp1(234, x) * 1.4 + tone * (x - gl.lp1(1063, x)) * 1.2 + fat * 0.6 * x;
comp = gl.levelled(drive, -0.4, -12.0, 2.3);
process = gl.upX : boost : clip : gl.dnX : tilt : gl.lp1(10000) : gl.out(comp, level);
