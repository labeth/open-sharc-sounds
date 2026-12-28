// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Attack Fuzz";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Three-transistor fuzz: more attack and cut than the round one, with long sustain";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.attack";
declare tags "fuzz,vintage,aggressive";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Attack[style:knob][tooltip:Gain between the first and second transistor]", 7, 0, 10, 0.1) / 10;
tone = gl.toneKnob(2, 6);
level = gl.levelKnob(3);
gatek = hslider("[04]Starve[style:knob][tooltip:Leakage of the first transistor: notes die off abruptly at high settings]", 2, 0, 10, 0.1) / 10;

// "First distortion": makes the sound much stronger and presses its tops. The gain is set here.
s1 = gl.hpX(90) : gl.gainX(8 + 90 * gl.taper(drive)) : gl.asymX(0.35, 0.9) : gl.lpX(6500);
// An underbiased stage passes nothing until the signal exceeds the missing bias.
dead = gl.crossX(0.98 * min(1, 6 * gatek), 0.02 + 0.25 * gatek);
// "Second distortion": makes the sound much stronger and presses its tops.
s2 = gl.hpX(110) : dead : gl.gainX(5) : gl.asymX(0.8, 0.45);
comp = gl.levelled(drive, -14.0, -3.2, 0.4);
process =
    gl.upX
    : s1
    : s2
    : gl.dnX
    : gl.lp1(gl.span(1300, 12000, tone))
    // Its middle stands before the upper middle; the cut comes from less bass and more treble.
    : gl.bell(850, 0.8, 1.5) : gl.loshelf(500, 0.7, 0.45) : gl.hishelf(3800, 0.8, 1.4)
    : gl.out(comp, level);
