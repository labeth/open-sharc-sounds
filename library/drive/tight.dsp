// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Tight Distortion";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Modern high-gain distortion with separate tightness, a fast gate and a precise low end for low tunings";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.tight";
declare tags "distortion,metal,modern,gate";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Gain[style:knob][tooltip:Gain into the clipping stage]", 6, 0, 10, 0.1) / 10;
tight = hslider("[02]Tight[style:knob][tooltip:Bass cut before the clipping]", 5, 0, 10, 0.1) / 10;
body = hslider("[03]Body[style:knob][tooltip:Low-end weight after the clipping]", 5, 0, 10, 0.1) / 10;
bright = hslider("[04]Bright[style:knob][tooltip:Presence at 3.5 kHz]", 5, 0, 10, 0.1) / 10;
gate = hslider("[05]Gate[style:knob][unit:dB][tooltip:Level under which the sound is closed off; -80 is off]", -60, -80, -30, 1);
level = gl.levelKnob(6);

s1 =
    gl.hpX(gl.span(60, 600, tight))
    : gl.gainX(10 + 160 * gl.taper(drive))
    : gl.asymX(0.7, 1)
    : gl.lpX(7500);
s2 = gl.hpX(90) : gl.gainX(8) : gl.softlimX(0.6);
eq =
    gl.bell(120, 0.9, gl.db(14 * body - 4))
    : gl.bell(3500, 0.8, gl.db(14 * bright - 5))
    : gl.lpq(7500, 0.75);
dirt = gl.upX : s1 : s2 : gl.dnX : eq;
comp = gl.levelled(drive, -16.2, -2.8, 1.0);
process(x) = dirt(x) * gl.gate(gate, 0.04, x) : gl.out(comp, level);
