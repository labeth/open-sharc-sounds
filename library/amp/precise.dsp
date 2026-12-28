// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Precise High Gain";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "High-gain head: controlled lows, fine-grained saturation, active equaliser";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.precise";
declare tags "amp,high gain,european,metal,modern";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6);
bass = gl.bassKnob(2, 5);
mid = gl.midKnob(3, 5);
treb = gl.trebleKnob(4, 5);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
deep = hslider("[08]Depth[style:knob][tooltip:Low-frequency peak of the power amplifier]", 5, 0, 10, 0.1) / 10;
mode = nentry("[09]Mode[style:menu{'Crunch':0;'Lead':1}][tooltip:Crunch bypasses one stage]", 1, 0, 1, 1);

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v1 = gl.inputX(25, 200, 0.45, 0.45) : gl.gainX(3 + 75 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.coupleX(110, 0.3) : gl.lpX(7500) : gl.triodeX(1.5 + 3.5 * mode, 0.5);
// "Third valve": bends the wave as a valve does, and more so when it is pushed harder.
v3 = gl.coupleX(90, 0.3) : gl.lpX(6500) : gl.triodeX(3, 0.65);
// "Tone controls": bass, middle and treble, each with a range of its own.
// Active equaliser after the gain stages: independent bands instead of a passive network.
eq =
    gl.loshelfX(140, 0.7, gl.db(18 * (bass - 0.5)))
    : gl.bellX(650, 0.6, gl.db(18 * (mid - 0.5) - 4))
    : gl.hishelfX(2600, 0.6, gl.db(18 * (treb - 0.5) + 1))
    : gl.lpX(9000);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.masterX(1.2, master) : gl.presenceX(3600, 0.7, 1.2, pres) : gl.pushpullX(0.1, 0.05, 1);
comp = gl.levelled(drive, -14.9, -10.0, 3.3) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : v3
    : eq
    : pa
    : gl.dnX
    : gl.bell(95, 0.9, 1 + deep)
    : gl.out(comp, level);
