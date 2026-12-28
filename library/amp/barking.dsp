// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Barking Lead";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Master-volume head: a cold-biased extra stage gives tight, barking hard rock";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.barking";
declare tags "amp,high gain,rock,metal";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6.5);
bass = gl.bassKnob(2, 4.5);
mid = gl.midKnob(3, 6);
treb = gl.trebleKnob(4, 6);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
sag = gl.sagKnob(8, 2);
bright = hslider("[09]Bright Cap[style:knob][tooltip:Treble passed around the gain control at low gain]", 6, 0, 10, 0.1) / 10;

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v1 =
    gl.inputX(15, 340, 0.5, 0.45)
    : gl.loX(900, 1, 1 + 1.4 * bright * (1 - drive))
    : gl.gainX(1 + 70 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
// Second stage with a 10k cathode resistor: cold, it clips one half early.
v2 = gl.stageX(35, 0.7, 3.6, 1, 8500);
// "Third valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls are in it.
v3 = gl.coupleX(30, 0.5) : gl.triodeX(1.4, 0.4) : gl.followerX : gl.stackCrunch(treb, mid, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.masterX(1.8, master) : gl.presenceX(2800, 0.8, 1, pres) : gl.pushpullX(1.6 * sag, 0.06, 1);
comp = gl.levelled(drive, -4.2, -21.1, 11.0) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : v3
    : pa
    : gl.dnX
    : gl.trafo(35, 0.2)
    : gl.load(110, 0.3)
    : gl.out(comp, level);
