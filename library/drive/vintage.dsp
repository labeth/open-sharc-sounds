// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Vintage Distortion";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Early op-amp distortion whose bass thins out as the gain rises; germanium or silicon clipping";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.vintage";
declare tags "distortion,vintage,lead";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Distortion[style:knob][tooltip:Gain into the clipping stage]", 6, 0, 10, 0.1) / 10;
tone = hslider("[02]Tone[style:knob][tooltip:Treble cut after the diodes]", 6, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
dio = nentry("[04]Diodes[style:menu{'Germanium':0;'Silicon':1}][tooltip:Germanium is softer and clips earlier]", 0, 0, 1, 1);

// Gain leg: 4.7k plus a 1M pot with 47 nF, so the high-pass corner rises with the gain (3 to 720 Hz).
r = 4.7 + 1000 * gl.taper(1 - drive) * (1 - drive);
g = 1 + 1000 / r;
lim = 0.35 + 0.25 * dio;
// "Lift the top": adds a stronger copy of the high part, so that it gets rough first.
lift = gl.wiresX <: ((gl.hpX(3386 / r) : gl.gainX(g - 1)), gl.wiresX) : gl.addX;
comp = gl.levelled(drive, -1.0, -21.6, 10.6);
process =
    gl.hp1(18)
    : gl.upX
    : lift
    : gl.lpX(gl.clamp(3000, 20000, 1.0e6 / g))
    : gl.hardlimX(4)
    : gl.softlimX(lim)
    : gl.dnX
    : gl.lp1(gl.span(1200, 14000, tone))
    : *(0.35 / lim)
    : gl.out(comp, level);
