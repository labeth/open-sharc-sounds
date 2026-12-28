// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Open Crunch";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Head driven by its power stage: open crunch, strong upper middle, big transformer";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.opencrunch";
declare tags "amp,crunch,rock,vintage";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6.5);
bass = gl.bassKnob(2, 4);
mid = gl.midKnob(3, 5);
treb = gl.trebleKnob(4, 6);
master = gl.masterKnob(5, 7.5);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
sag = gl.sagKnob(8, 4);
jump = hslider("[09]Normal Ch[style:knob][tooltip:Level of the darker second channel linked in parallel]", 3, 0, 10, 0.1) / 10;

// "First valve": bends the wave as a valve does, and more so when it is pushed harder.
// Bright channel (0.68 uF cathode capacitor, 500 pF over the volume pot) and dark channel mixed
// into the second stage, cathode follower, tone network, long-tail splitter, four pentodes.
v1 = gl.coupleX(15, 0) : gl.triodeX(1, 0.45);
// "Bright channel": one of the two ways through the amplifier, with a volume of its own.
hi =
    gl.bypassX(170, 0.55)
    : gl.loX(700, 1, 1.9 - 0.9 * drive)
    : gl.gainX(1 + 55 * gl.taper(drive));
// "Dark channel": one of the two ways through the amplifier, with a volume of its own.
lo = gl.lpX(1800) : gl.gainX(26 * jump * jump);
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls
// are in it.
v2 =
    gl.coupleX(20, 0.6)
    : gl.triodeX(1.6, 0.5)
    : gl.followerX
    : gl.lpX(9500)
    : gl.stackCrunch(treb, mid, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.masterX(1.6, master)
    : gl.coupleX(25, 0.7)
    : gl.presenceX(2600, 0.8, 1, pres)
    : gl.powerX(sag, 0.07, 1, 0.95);
comp = gl.levelled(drive, -6.6, -13.5, 3.8) + gl.mastered(master);
process =
    gl.upX
    : v1 <: (hi, lo)
    : gl.addX
    : v2
    : pa
    : gl.dnX
    : gl.trafo(35, 0.3)
    : gl.load(110, 0.3)
    : gl.out(comp, level);
