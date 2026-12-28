// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Dual Drive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two complete overdrives in series, each with its own gain and tone, for stacked sounds";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.dual";
declare tags "overdrive,stacked,lead";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Drive A[style:knob][tooltip:Gain of the first, mid-focused stage]", 3, 0, 10, 0.1) / 10;
tonea = hslider("[02]Tone A[style:knob][tooltip:Treble of the first stage]", 5, 0, 10, 0.1) / 10;
driveb = hslider("[03]Drive B[style:knob][tooltip:Gain of the second, full-range stage]", 4, 0, 10, 0.1) / 10;
toneb = hslider("[04]Tone B[style:knob][tooltip:Treble of the second stage]", 5.5, 0, 10, 0.1) / 10;
level = gl.levelKnob(5);
order = nentry("[06]Order[style:menu{'A into B':0;'B into A':1}][tooltip:Which overdrive comes first]", 0, 0, 1, 1);

// Both stages are computed in one oversampled chain; Order swaps the gains, corners and limits.
o(a, b) = gl.mix(a, b, order);
ga = 2 + 40 * gl.taper(drive);
gb = 1.5 + 30 * gl.taper(driveb);
// "First distortion": makes the sound much stronger and presses its tops.
s1 = gl.hpX(o(500, 60)) : gl.gainX(o(ga, gb)) : gl.softlimX(o(0.5, 0.7)) : gl.lpX(o(fa, fb));
// "Second distortion": makes the sound much stronger and presses its tops.
s2 = gl.hpX(o(60, 500)) : gl.gainX(o(gb, ga)) : gl.softlimX(o(0.7, 0.5));
fa = gl.span(1200, 9000, tonea);
fb = gl.span(1200, 9000, toneb);
// "One stage with some of the plain sound": bends the wave and adds what went in.
mixin(f, w) = gl.wiresX <: (f, gl.gainX(w)) : gl.addX;
comp = gl.db(gl.levelled(drive, -7.4, -6.5, 0.2)) / (1 + 0.8 * driveb);
process =
    gl.hp1(25)
    : gl.upX
    : mixin(s1, 0.8)
    : s2
    : gl.dnX
    : gl.lp1(o(fb, fa))
    : *(comp)
    : gl.out(0, level);
