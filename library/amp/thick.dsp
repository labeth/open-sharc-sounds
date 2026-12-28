// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Thick Head";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Head with fuzzy, thick low middle and a stepped low-cut voice";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.thick";
declare tags "amp,crunch,doom,thick";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6);
bass = gl.bassKnob(2, 5);
treb = gl.trebleKnob(3, 5.5);
fac = hslider("[04]Low Voice[style:knob][tooltip:Size of a coupling capacitor: low values thin the sound out]", 7, 0, 10, 0.1) / 10;
master = gl.masterKnob(5, 7);
level = gl.levelKnob(6);
hf = hslider("[07]HF Drive[style:knob][tooltip:Upper harmonics of the power amplifier]", 4, 0, 10, 0.1) / 10;
sag = gl.sagKnob(8, 5);

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls are in it.
v1 =
    gl.coupleX(gl.span(600, 25, fac), 0)
    : gl.triodeX(1, 0.4)
    : gl.loX(250, gl.db(18 * (bass - 0.6)), 1)
    : gl.loX(1500, 1, gl.db(22 * (treb - 0.5)));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v2 = gl.gainX(1 + 55 * gl.taper(drive)) : gl.stageX(20, 0.8, 2.2, 0.4, 6000);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.masterX(3, master)
    : gl.coupleX(25, 1)
    : gl.presenceX(2000, 0.7, 1.2, hf)
    : gl.powerX(sag, 0.11, 0.9, 1.05);
comp = gl.levelled(drive, -7.8, -22.2, 11.1) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : pa
    : gl.dnX
    : gl.trafo(25, 0.5)
    : gl.load(95, 0.4)
    : gl.out(comp, level);
