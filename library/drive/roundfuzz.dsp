// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Round Fuzz";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two-transistor fuzz: thick and woolly, cleans up with the guitar volume; germanium or silicon";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.roundfuzz";
declare tags "fuzz,vintage,germanium";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Fuzz[style:knob][tooltip:Gain into the clipping stage]", 8, 0, 10, 0.1) / 10;
bias = hslider("[02]Bias[style:knob][tooltip:Collector voltage of the second transistor: low is choked, 5 is round, high is gated]", 5, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
dio = nentry("[04]Transistor[style:menu{'Germanium':0;'Silicon':1}][tooltip:Silicon has more gain and a sharper edge]", 0, 0, 1, 1);
inp = hslider("[05]Input Trim[style:knob][tooltip:Loading of the guitar: turn down to clean up as the guitar volume does]", 10, 0, 10, 0.1) / 10;

// The feedback pair has a gain of a few hundred. The second transistor saturates hard on one side and
// runs out of current softly on the other; the bias sets the ratio.

// "Guitar volume": a soft signal gets less gain, down to a fifth, so the fuzz cleans up when you play softly
// or turn the guitar down.
// The guitar feeds a low resistance: with its volume turned down it is a weak source, and the pair has much less
// gain for it. A soft signal stands for that: under -23 dBFS it gets less, down to a fifth of the gain.
weak = abs : gl.ar(gl.tc(0.002), gl.tc(0.4)) : /(0.07) : gl.clamp(0.2, 1);
g = (2 + 26 * gl.taper(drive)) * (1 + 0.8 * dio) * (0.03 + 0.97 * gl.taper(inp));
a = 0.12 + 0.35 * bias;
// "First distortion": makes the sound much stronger and presses its tops.
s1 = gl.gainX(g) : gl.asymX(0.5, 1.2) : gl.lpX(5500 + 5000 * dio);
// Above the middle the second transistor needs a note of some size to conduct at all.
cold = max(0, 2 * bias - 1);
// "Second distortion": swallows what is quiet and presses what is loud, so that notes splutter as they fade.
s2 = gl.crossX(0.98 * cold, 0.02 + 0.05 * cold) : gl.gainX(0 - 6) : gl.asymX(1 - a, 0.15 + a);
comp = gl.levelled(drive, -10.6, -5.2, 0.2);
process =
    gl.hp1(35)
    <: (_, weak) : *
    : gl.lp1(gl.span(3500, 12000, inp))
    : gl.upX
    : s1
    : gl.hpX(20)
    : s2
    : gl.dnX
    : gl.lo1(200, 0.8, 1)
    : gl.out(comp, level);
