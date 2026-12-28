// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Cheap Combo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Cheap combo with a tiny transformer: early mush, wonderful for slide";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.cheap";
declare tags "amp,crunch,lo-fi,vintage";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Volume[style:knob][tooltip:The only gain control]", 6.5, 0, 10, 0.1) / 10;
tone = hslider("[02]Tone[style:knob][tooltip:Treble bleed]", 6, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
sag = gl.sagKnob(4, 8);
iron = hslider("[05]Transformer[style:knob][tooltip:Saturation of the small output transformer]", 7, 0, 10, 0.1) / 10;

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v1 =
    gl.coupleX(40, 0)
    : gl.gainX(1.5)
    : gl.triodeX(1, 0.3)
    : gl.lpX(gl.span(900, 9000, tone))
    : gl.gainX(1.3 + 50 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.coupleX(55, 1) : gl.triodeX(1.6, 0.65);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.coupleX(60, 1) : gl.gainX(1.8) : gl.crossX(0.45, 0.04) : gl.powerX(sag, 0.2, 0.8, 0.65);
comp = gl.levelled(drive, -8.6, -14.0, 6.8);
process =
    gl.upX
    : v1
    : v2
    : pa
    : gl.dnX
    : gl.trafo(130, 0.2 + 1.2 * iron)
    : gl.load(130, 0.7)
    : gl.out(comp, level);
