// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Smooth Overdrive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Tone network first, two overdrive stages after it: smooth, touch sensitive";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.smoothlead";
declare tags "amp,lead,smooth";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 5);
bass = hslider("[02]Bass[style:knob][tooltip:Bass in front of the gain: low is tight, high is loose and thick]", 4.5, 0, 10, 0.1) / 10;
mid = gl.midKnob(3, 6);
treb = gl.trebleKnob(4, 5.5);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
ratio = hslider("[07]OD Level[style:knob][tooltip:Drive into the second overdrive stage]", 5, 0, 10, 0.1) / 10;
pres = gl.presenceKnob(8, 5);
sag = gl.sagKnob(9, 4);

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
// The tone controls are in it.
v1 =
    gl.inputX(12, 60, 0.7, 0.5)
    : gl.stackLead(treb, mid, bass)
    : gl.gainX(1 + 30 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.stageX(25, 0.2, 2.2, 0.5, 6500);
// "Third valve": bends the wave as a valve does, and more so when it is pushed harder.
v3 =
    gl.coupleX(70, 0.4)
    : gl.gainX(0.8 + 1.6 * drive)
    : gl.triodeX(1 + 2.4 * ratio, 0.5)
    : gl.lpX(5200);
// "Fourth valve": bends the wave as a valve does, and more so when it is pushed harder.
v4 = gl.stageX(45, 0.4, 0.9, 0.55, 7500);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.masterX(3.7, master) : gl.presenceX(3000, 0.75, 0.9, pres) : gl.pushpullX(sag, 0.1, 1);
comp = gl.levelled(drive, 1.3, -36.7, 16.5) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : v3
    : v4
    : pa
    : gl.dnX
    : gl.trafo(35, 0.3)
    : gl.load(100, 0.3)
    : gl.out(comp, level);
