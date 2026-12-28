// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Small Bass Combo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Small valve bass combo: round, thumpy, gently compressed";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.basssmall";
declare tags "amp,bass,tube,vintage,studio";

gl = library("guitar.lib");

drive = hslider("[01]Volume[style:knob][tooltip:Gain; the power valves give in above 6]", 6.5, 0, 10, 0.1) / 10;
bass = gl.bassKnob(2, 5.5);
treb = gl.trebleKnob(3, 4);
level = gl.levelKnob(4);
sag = gl.sagKnob(5, 6);

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls are in it.
v1 =
    gl.coupleX(8, 0)
    : gl.triodeX(1, 0.5)
    : gl.loX(90, gl.db(18 * (bass - 0.5)), 1)
    : gl.loX(1800, 1, gl.db(20 * (treb - 0.5)));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v2 = gl.gainX(1 + 26 * gl.taper(drive)) : gl.stageX(15, 0.5, 1.6, 0.45, 6500);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.coupleX(18, 0.5) : gl.powerX(sag, 0.18, 0.95, 0.9) : gl.lpX(4000);
comp = gl.levelled(drive, -3.6, -22.0, 7.0);
process =
    gl.upX
    : v1
    : v2
    : pa
    : gl.dnX
    : gl.trafo(42, 0.9)
    : gl.load(85, 0.9)
    : gl.out(comp, level);
