// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Dynamic EQ";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two bells that move only when their band gets loud (or soft): keeps the low end and the bite in check";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.dynamic";
declare tags "eq,dynamic,adaptive";

gl = library("guitar.lib");

fa = hslider("[01]Low Freq[style:knob][unit:Hz][scale:log][tooltip:Centre of the low band]", 160, 50, 800, 1);
ga = hslider("[02]Low Gain[style:knob][unit:dB][tooltip:Gain of the low band when it is loud]", -6, -15, 15, 0.5);
ta = hslider("[03]Low Thresh[style:knob][unit:dB][tooltip:Level in the band at which it acts]", -32, -60, 0, 0.5);
fb = hslider("[04]High Freq[style:knob][unit:Hz][scale:log][tooltip:Centre of the high band]", 3000, 800, 10000, 10);
gb = hslider("[05]High Gain[style:knob][unit:dB][tooltip:Gain of the high band when it is loud]", -6, -15, 15, 0.5);
tb = hslider("[06]High Thresh[style:knob][unit:dB][tooltip:Level in the band at which it acts]", -40, -60, 0, 0.5);
rel = hslider("[07]Release[style:knob][unit:ms][scale:log][tooltip:Recovery of both bands]", 120, 10, 800, 1);
level = hslider("[08]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

// x + band (a - 1) with a unit-gain band-pass is a bell of gain a at the centre.
dyn(f, g, th, x) = b * (gl.db(g * w) - 1) with {
    b = gl.bpq(f, 1, x);
    e = abs(b) : gl.ar(gl.tc(0.004), gl.tc(rel * 0.001));
    w = gl.sq(e) / (gl.sq(e) + gl.db(2 * th)); // 0..1, half at the threshold
};
// "Two moving bands": each band is raised or lowered as far as the sound is loud there.
bands(x) = x + dyn(fa, ga, ta, x) + dyn(fb, gb, tb, x);
process(x) = bands(x) * gl.db(level);
