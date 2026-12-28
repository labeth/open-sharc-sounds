// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Touch Head";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Head without much feedback: explosive, harmonically rich, cleans up from the guitar";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.touch";
declare tags "amp,crunch,touch sensitive";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6.5);
bass = gl.bassKnob(2, 4);
mid = gl.midKnob(3, 5);
treb = gl.trebleKnob(4, 6);
master = gl.masterKnob(5, 8);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
sag = gl.sagKnob(8, 3);
bias = hslider("[09]Bias[style:knob][tooltip:Power valve bias: low is hot and smooth, high is cold with crossover edge]", 5, 0, 10, 0.1) / 10;

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v1 =
    gl.coupleX(12, 0)
    : gl.triodeX(1, 0.4)
    : gl.gainX(1 + 40 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.stageX(30, 0.4, 1.8, 0.35, 12000);
// "Third valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls are in it.
v3 = gl.coupleX(40, 0.7) : gl.triodeX(1.6, 0.75) : gl.stackCrunch(treb, mid, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.masterX(1.2, master)
    : gl.coupleX(40, 0.9)
    : gl.presenceX(3600, 0.8, 1.1, pres)
    : gl.crossoverX(bias)
    : gl.powerX(3.2 * sag, 0.05, 0.95, 0.85);
comp = gl.levelled(drive, -0.6, -27.5, 11.6) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : v3
    : pa
    : gl.dnX
    : gl.trafo(35, 0.3)
    : gl.loshelf(110, 0.7, 1.5)
    : gl.bell(800, 0.6, 0.72)
    : gl.load(100, 0.4)
    : gl.out(comp, level);
