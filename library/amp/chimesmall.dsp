// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Small Chime Combo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Smaller class A combo: earlier break-up, more middle, looser bass";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.chimesmall";
declare tags "amp,chime,small";

gl = library("guitar.lib");

drive = hslider("[01]Volume[style:knob][tooltip:Gain of the preamplifier]", 6, 0, 10, 0.1) / 10;
tone = hslider("[02]Tone[style:knob][tooltip:One-knob tone: treble bleed against bass]", 5.5, 0, 10, 0.1) / 10;
cutc = hslider("[03]Cut[style:knob][tooltip:Treble cut in the phase splitter]", 3, 0, 10, 0.1) / 10;
master = gl.masterKnob(4, 7);
level = gl.levelKnob(5);
sag = gl.sagKnob(6, 7);

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v1 =
    gl.coupleX(35, 0)
    : gl.triodeX(1, 0.4)
    : gl.loX(700, 1.5 - tone, 0.5 + tone)
    : gl.gainX(2 + 100 * gl.taper(drive))
    : gl.lpX(9000);
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.coupleX(45, 0.8) : gl.triodeX(1, 0.6);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.gainX(0.5 + 2.6 * master * master)
    : gl.coupleX(60, 1)
    : gl.lpX(gl.span(12000, 1500, cutc))
    : gl.powerX(sag, 0.15, 0.8, 0.75);
comp = gl.levelled(drive, -9.4, -19.3, 9.9) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : pa
    : gl.dnX
    : gl.bell(1700, 0.7, 2)
    : gl.trafo(70, 0.7)
    : gl.load(105, 0.9)
    : gl.out(comp, level);
