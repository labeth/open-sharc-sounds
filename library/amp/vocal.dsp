// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Vocal Lead";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Four round gain stages behind a middle lift, and a power stage that blooms: a singing, liquid lead";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.vocal";
declare tags "amp,high gain,lead";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6);
bass = gl.bassKnob(2, 5);
mid = gl.midKnob(3, 4.5);
treb = gl.trebleKnob(4, 6);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
tight = hslider("[08]Tight[style:knob][tooltip:Bass cut in front of the gain]", 4, 0, 10, 0.1) / 10;
sag = gl.sagKnob(9, 5);

// "Bring out the middle": takes bass away and lifts the middle, before the gain.
// The bass goes and the middle comes up before the gain, at the base rate, as that is linear. The stages are
// centred, the third exactly, and lose some treble, so that the clipping is round. A power stage without much
// feedback blooms.
voice = gl.lo1(200, 0.5, 1) : gl.hp1(gl.span(60, 400, tight)) : gl.bell(900, 0.6, 1.8);
// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v1 = gl.triodeX(2 + 70 * gl.taper(drive), 0.5);
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.stageX(60, 0.3, 3, 0.5, 5500);
// "Third valve": makes the sound much stronger and presses its tops.
v3 = gl.coupleX(80, 0.3) : gl.softlimX(1.5) : gl.gainX(-2.5) : gl.lpX(5000);
// "Fourth valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls
// are in it.
v4 = gl.coupleX(40, 0.3) : gl.triodeX(1.2, 0.35) : gl.stackCrunch(treb, mid, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.masterX(1.7, master) : gl.presenceX(2700, 0.8, 1.2, pres) : gl.powerX(2 * sag, 0.09, 1, 0.85);
// More drive into the limits would let the pick stand out too, but it swallows what the tone controls do.

// "Breathing supply": a loud note pulls the level down a little just after the pick, so the pick stands out.
bloom(x) = x / (1 + 1.4 * sag * (abs(x) : gl.ar(gl.tc(0.012), gl.tc(0.09))));
comp = gl.levelled(drive, -7.8, -10.7, 4.6) + gl.mastered(master);
process =
    voice
    : gl.upX
    : v1
    : v2
    : v3
    : v4
    : pa
    : gl.dnX
    : bloom
    : gl.trafo(35, 0.2)
    : gl.load(110, 0.6)
    : gl.out(comp, level);
