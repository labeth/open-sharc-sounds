// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Chime Combo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Class A combo without power amplifier feedback: bright, chiming, compressed";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.chime";
declare tags "amp,chime,class a";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 5.5);
bass = gl.bassKnob(2, 4);
treb = gl.trebleKnob(3, 6);
cutc = hslider("[04]Cut[style:knob][tooltip:Treble cut in the phase splitter]", 4, 0, 10, 0.1) / 10;
master = gl.masterKnob(5, 6);
level = gl.levelKnob(6);
sag = gl.sagKnob(7, 5);
brill = checkbox("[08]Boost[tooltip:Brilliance: extra treble gain in front]");

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
// Four small pentodes, cathode biased, no feedback: early soft clipping, the loudspeaker's impedance
// shapes the output.
v1 =
    gl.loX(900, 1 - 0.55 * brill, 1 + brill)
    : gl.coupleX(30, 0)
    : gl.triodeX(1, 0.45)
    : gl.gainX(1 + 50 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls
// are in it.
v2 = gl.coupleX(40, 0.5) : gl.triodeX(1.6, 0.5) : gl.followerX : gl.stackChime(treb, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.gainX(0.8 + 9 * master * master)
    : gl.coupleX(50, 0.7)
    : gl.lpX(gl.span(14000, 1800, cutc))
    : gl.pushpullX(sag, 0.12, 0.85);
comp = gl.levelled(drive, -5.5, -26.9, 12.8) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : pa
    : gl.dnX
    : gl.trafo(50, 0.4)
    : gl.load(90, 0.8)
    : gl.out(comp, level);
