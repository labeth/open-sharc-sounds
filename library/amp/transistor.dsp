// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Transistor Clean";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Solid-state clean combo: flat, bright, immediate, with hard rails and a diode distortion";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.transistor";
declare tags "amp,clean,solid state";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 4);
bass = gl.bassKnob(2, 5);
mid = gl.midKnob(3, 5);
treb = gl.trebleKnob(4, 5.5);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
bright = checkbox("[07]Bright[tooltip:Treble lift in front]");
dist = hslider("[08]Distortion[style:knob][tooltip:The diode distortion circuit of the preamplifier]", 0, 0, 10, 0.1) / 10;

// "Preamplifier": makes the guitar stronger and keeps it nearly clean.
pre =
    gl.hp1(20)
    : gl.lo1(1500, 1, 1 + 0.9 * bright)
    : gl.upX
    : gl.gainX(1 + 14 * drive * drive)
    : gl.softlimX(4);
// "Distortion": pushes the sound against a ceiling, and takes off the sharpest top.
dirt = gl.gainX(1 + 60 * gl.taper(dist)) : gl.softlimX(gl.mix(4, 0.6, min(1, 4 * dist))) : gl.lpX(gl.mix(30000, 5500, min(1, 4 * dist)));
// "Tone controls": bass, middle and treble, each with a range of its own.
// Active tone controls around operational amplifiers: flat in the middle position, unlike a passive network.
eq =
    gl.loshelfX(120, 0.6, gl.db(24 * (bass - 0.5)))
    : gl.bellX(700, 0.6, gl.db(18 * (mid - 0.5)))
    : gl.hishelfX(3500, 0.6, gl.db(24 * (treb - 0.5)));
// "Power amp": the part that drives the speaker. Strong notes are cut off.
pa = gl.gainX(0.1 + 1.6 * master * master) : gl.hardlimX(0.7);
comp = gl.levelled(drive, 8.0, -30.5, 9.3) + gl.mastered(master);
process = pre : dirt : eq : pa : gl.dnX : gl.out(comp, level);
