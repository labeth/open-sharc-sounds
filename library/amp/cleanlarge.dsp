// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Large Clean Combo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Large clean combo: deep, scooped, glassy, with a stiff power section";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.cleanlarge";
declare tags "amp,clean";

gl = library("guitar.lib");

drive = gl.gainKnob(1, 4);
bass = gl.bassKnob(2, 4);
mid = gl.midKnob(3, 5);
treb = gl.trebleKnob(4, 5.5);
master = gl.masterKnob(5, 4);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
sag = gl.sagKnob(8, 2);
bright = checkbox("[09]Bright[tooltip:Treble bypass around the volume control]");

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls are in it.
// First stage, tone network, volume, recovery stage; four large pentodes with strong feedback.
v1 = gl.inputX(10, 80, 0.6, 0.5) : gl.stackClean(treb, mid, bass);
// "Volume": sets how hard the next valve is pushed. The gain is set here.
vol = gl.loX(1600, 1, 1 + bright * (1 - drive)) : gl.gainX(1 + 26 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.stageX(12, 0.3, 1.3, 0.5, 11000);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.masterX(4.5, master)
    : gl.presenceX(3500, 0.75, 0.9, pres)
    : gl.pushpullX(1.6 * sag, 0.08, 1.05);
comp = gl.levelled(drive, 16.7, -24.8, -0.7) + gl.mastered(master);
// "Scooped": less of the lower middle than the tone controls take out alone.
scoop = gl.bell(420, 0.7, 0.77);
process =
    gl.upX
    : v1
    : vol
    : v2
    : pa
    : gl.dnX
    : scoop
    : gl.trafo(28, 0.1)
    : gl.load(95, 0.2)
    : gl.out(comp, level);
