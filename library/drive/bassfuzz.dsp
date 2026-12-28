// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Bass Fuzz";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Square, thick bass fuzz with a clean blend that keeps the fundamental";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.bassfuzz";
declare tags "bass,fuzz,synth like";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Fuzz[style:knob][tooltip:Gain into the clipping stage]", 6, 0, 10, 0.1) / 10;
blend = hslider("[02]Clean[style:knob][tooltip:Level of the clean bass under the fuzz]", 4, 0, 10, 0.1) / 10;
scoop = hslider("[03]Scoop[style:knob][tooltip:Middle cut of the fuzz]", 4, 0, 10, 0.1) / 10;
tone = hslider("[04]Tone[style:knob][tooltip:Low-pass of the fuzz]", 4, 0, 10, 0.1) / 10;
level = gl.levelKnob(5);

fz =
    gl.upX
    : gl.hpX(45)
    : gl.gainX(6 + 120 * gl.taper(drive))
    : gl.lpX(3000)
    : gl.hpX(30)
    : gl.gainX(7)
    : gl.asymX(0.4, 0.5)
    : gl.dnX;
eq = gl.bell(600, 0.7, gl.db(0 - 16 * scoop)) : gl.lpq(gl.span(500, 7000, tone), 0.8);
comp = gl.db(gl.levelled(drive, -11.0, -3.3, 1.6));
process(x) = (comp * eq(fz(x)) + blend * 1.4 * gl.lp1(1200, x)) : gl.out(0, level);
