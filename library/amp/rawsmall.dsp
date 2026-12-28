// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Raw Small Combo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Small single-ended combo with one tone control: compressed, harmonically rich";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.rawsmall";
declare tags "amp,crunch,small,single ended";

gl = library("guitar.lib");

drive = hslider("[01]Volume[style:knob][tooltip:The only gain control; above 5 the whole amplifier distorts]", 6, 0, 10, 0.1) / 10;
tone = hslider("[02]Tone[style:knob][tooltip:Treble bleed around the volume control]", 6, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
sag = gl.sagKnob(4, 7);
neg = hslider("[05]Feedback[style:knob][tooltip:Negative feedback: less is louder, wilder and darker]", 5, 0, 10, 0.1) / 10;

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
// One output valve in class A: its limits differ, so the second harmonic stays at any level.
v1 =
    gl.inputX(12, 15, 0.8, 0.4)
    : gl.gainX(1 + 45 * gl.taper(drive))
    : gl.loX(1200, 1, 0.35 + 1.6 * tone * tone);
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.stageX(20, 0.8, 1.4, 0.55, 8000);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.gainX(1.6 + 1.6 * (1 - neg)) : gl.coupleX(40, 1) : gl.powerX(sag, 0.1, 0.75, 1.3);
// An eight inch speaker in a small box: a nasal middle.
comp = gl.levelled(drive, -8.2, -20.2, 9.7);
process =
    gl.upX
    : v1
    : v2
    : pa
    : gl.dnX
    : gl.trafo(75, 0.8)
    : gl.bell(800, 0.8, 1.35)
    : gl.load(120, 0.8 - 0.6 * neg)
    : gl.out(comp, level);
