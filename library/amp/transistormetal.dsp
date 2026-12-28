// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Transistor Metal";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Solid-state high gain: razor-sharp, dry, scooped";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.transistormetal";
declare tags "amp,high gain,solid state,metal";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6.5);
bass = gl.bassKnob(2, 6);
mid = gl.midKnob(3, 4);
treb = gl.trebleKnob(4, 6);
master = gl.masterKnob(5, 6);
level = gl.levelKnob(6);
cont = hslider("[07]Contour[style:knob][tooltip:Depth of the middle scoop]", 5, 0, 10, 0.1) / 10;
low = hslider("[08]Low End[style:knob][tooltip:Peak at 90 Hz]", 6, 0, 10, 0.1) / 10;

// "First distortion": makes the sound much stronger and presses its tops. The gain is set here.
s1 = gl.hpX(90) : gl.gainX(4 + 60 * gl.taper(drive)) : gl.softlimX(0.9) : gl.lpX(9000);
// "Second distortion": makes the sound much stronger and presses its tops.
s2 = gl.hpX(130) : gl.gainX(12) : gl.asymX(0.8, 1.1) : gl.lpX(6500);
// "Tone controls": bass, middle and treble, each with a range of its own.
eq = gl.bell(520, 0.6, gl.db(-16 * cont)) : gl.bell(90, 1, 1 + 1.4 * low);
// "Power amp": the part that drives the speaker. Strong notes are cut off.
pa = gl.gainX(1 + 7 * master * master) : gl.hardlimX(1.2);
comp = gl.levelled(drive, -20.2, -3.4, 0.8) + gl.mastered(master);
process =
    gl.lo1(1500, 0.6, 1.6)
    : gl.upX
    : s1
    : s2
    : gl.stackModern(treb, mid, bass)
    : pa
    : gl.dnX
    : eq
    : gl.out(comp, level);
