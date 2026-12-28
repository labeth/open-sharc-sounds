// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Parametric Metal";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two clipping stages between a mid peak and a deep EQ with a sweepable middle: saturated modern metal";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.sweepmetal";
declare tags "distortion,metal,eq,high gain";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Distortion[style:knob][tooltip:Gain into the clipping stage]", 6, 0, 10, 0.1) / 10;
low = hslider("[02]Low[style:knob][unit:dB][tooltip:Low shelf at 100 Hz]", 2, -15, 15, 0.5);
mid = hslider("[03]Mid[style:knob][unit:dB][tooltip:Bell at Mid Freq]", -4, -15, 15, 0.5);
midf = hslider("[04]Mid Freq[style:knob][unit:Hz][scale:log][tooltip:Centre of the middle control]", 700, 200, 5000, 10);
high = hslider("[05]High[style:knob][unit:dB][tooltip:High shelf at 4 kHz]", 0, -15, 15, 0.5);
level = gl.levelKnob(6);

// "First distortion": makes the sound much stronger and presses its tops. The gain is set here.
// A peak at 1 kHz before the clipping focuses the distortion; stages at 100 Hz tighten the bass.
s1 =
    gl.hpX(140)
    : gl.gainX(6 + 130 * gl.taper(drive))
    : gl.softlimX(0.8)
    : gl.hpX(100)
    : gl.lpX(5000);
// "Second distortion": makes the sound much stronger and presses its tops.
s2 = gl.gainX(8) : gl.softlimX(0.6);
// "Tone controls": bass, middle and treble, each with a range of its own.
eq =
    gl.bell(105, 1.1, 1.8)
    : gl.loshelf(100, 0.7, gl.db(low))
    : gl.belldb(midf, 0.9, mid)
    : gl.hishelf(4000, 0.7, gl.db(high))
    : gl.lpq(6800, 0.8);
comp = gl.levelled(drive, -14.1, -2.8, 1.2);
process = gl.bell(950, 0.8, 3.5) : gl.upX : s1 : s2 : gl.dnX : eq : gl.out(comp, level);
