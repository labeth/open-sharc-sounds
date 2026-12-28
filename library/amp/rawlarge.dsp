// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Raw Large Combo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Early large combo circuit: fat low middle, raw drive, supply squeeze";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.rawlarge";
declare tags "amp,crunch,vintage";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6);
bass = gl.bassKnob(2, 4);
mid = gl.midKnob(3, 6);
treb = gl.trebleKnob(4, 6);
master = gl.masterKnob(5, 7);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
sag = gl.sagKnob(8, 6);

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
// The tone network follows a cathode follower, which compresses the positive peaks into it.
v1 = gl.inputX(10, 20, 0.7, 0.45) : gl.gainX(1 + 45 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls
// are in it.
v2 =
    gl.coupleX(20, 0.6)
    : gl.triodeX(1.5, 0.5)
    : gl.followerX
    : gl.lpX(9000)
    : gl.stackEarly(treb, mid, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.masterX(5.6, master)
    : gl.coupleX(35, 0.8)
    : gl.presenceX(2800, 0.8, 0.8, pres)
    : gl.powerX(sag, 0.16, 1, 0.9);
comp = gl.levelled(drive, -7.6, -27.2, 12.7) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : pa
    : gl.dnX
    : gl.bell(220, 0.7, 1.8)
    : gl.trafo(40, 0.5)
    : gl.load(85, 0.35)
    : gl.out(comp, level);
