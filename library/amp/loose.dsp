// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Loose High Gain";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "High-gain head: uncut lows into a cold clipper and a sagging supply: huge, scooped, slow";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.loose";
declare tags "amp,high gain,metal,modern";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6.5);
bass = gl.bassKnob(2, 4.5);
mid = gl.midKnob(3, 3);
treb = gl.trebleKnob(4, 5.5);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
rect = nentry("[08]Supply[style:menu{'Soft':0;'Stiff':1}][tooltip:Soft sags under load, Stiff is tighter and louder]", 0, 0, 1, 1);
deep = hslider("[09]Deep[style:knob][tooltip:Low-frequency peak of the power amplifier]", 5, 0, 10, 0.1) / 10;

sag = 1.6 - 1.45 * rect;
// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
// Nothing cuts the bass before the gain: it is what makes the sound huge, and slow.
v1 =
    gl.coupleX(8, 0)
    : gl.triodeX(1, 0.45)
    : gl.gainX(2 + 60 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.stageX(15, 0.9, 4, 0.5, 7000);
// "Third valve": bends the wave as a valve does, and more so when it is pushed harder.
// The cold third stage gives the characteristic hard, asymmetric edge.
v3 = gl.stageX(20, 0.9, 5, 1, 7500);
// "Fourth valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls
// are in it.
v4 = gl.coupleX(12, 0.4) : gl.triodeX(1.2, 0.5) : gl.stackModern(treb, mid, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.masterX(2.6, master) : gl.presenceX(3200, 0.7, 1.4, pres) : gl.pushpullX(sag, 0.14, 1);
comp = gl.levelled(drive, -13.2, -6.8, 3.6) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : v3
    : v4
    : pa
    : gl.dnX
    : gl.trafo(18, 0.35)
    : gl.bell(85, 0.8, 1 + deep)
    : gl.out(comp, level);
