// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Bass Growl Head";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Solid-state bass head whose field-effect output stage bites: middle growl with a tight bottom";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.bassgrowl";
declare tags "amp,bass,solid state,rock,punk";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 5);
boost = hslider("[02]Boost[style:knob][tooltip:Second gain stage that brings the growl]", 5, 0, 10, 0.1) / 10;
bass = gl.bassKnob(3, 5);
mid = gl.midKnob(4, 6);
treb = gl.trebleKnob(5, 5);
cont = hslider("[06]Contour[style:knob][tooltip:Scoops the low middle and lifts both ends]", 2, 0, 10, 0.1) / 10;
level = gl.levelKnob(7);

// "First distortion": makes the sound much stronger and presses its tops. The gain is set here.
s1 = gl.gainX(1 + 10 * gl.taper(drive)) : gl.asymX(1.3, 1.6);
// "Second distortion": cuts the tops of the wave off.
s2 =
    gl.loX(180, 0.55, 1)
    : gl.gainX(1 + 9 * boost * boost)
    : gl.softlimX(1)
    : gl.hardlimX(0.75)
    : gl.lpX(7000);
// "Tone controls": bass, middle and treble, each with a range of its own.
eq =
    gl.loshelf(70, 0.7, gl.db(20 * (bass - 0.5) + 5 * cont + 4))
    : gl.bell(800, 0.7, gl.db(20 * (mid - 0.5)))
    : gl.bell(400, 0.6, gl.db(-12 * cont))
    : gl.hishelf(3000, 0.7, gl.db(20 * (treb - 0.5) + 4 * cont));
comp = gl.levelled(drive, -6.9, -9.4, -0.9);
process = gl.hp1(25) : gl.upX : s1 : s2 : gl.dnX : eq : gl.out(comp, level);
