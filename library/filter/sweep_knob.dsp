// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Sweep Knob";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "One knob for a transition: left of the middle it closes from above, right of it it thins out from below.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.sweep_knob";
declare tags "filter,one-knob,performance";

fx = library("fx_tone.lib");
pos = hslider("[11]Sweep[style:knob][unit:%][tooltip:-100 low-pass closed, 0 open, 100 high-pass closed; for a pedal]", -45, -100, 100, 0.1) * 0.01;
res = hslider("[12]Resonance[style:knob][unit:%][tooltip:Peak at the edge]", 35, 0, 100, 1) * 0.01;
time = hslider("[13]Glide[style:knob][unit:ms][scale:log][tooltip:The filter follows the knob with this delay]", 30, 5, 2000, 1);

p = fx.smoms(time, pos); k = fx.res2k(0.7 * res);
// the filter that waits at its end has no peak there
kl = fx.mix(1.42, k, min(1.0, 12.0 * max(0.0, 0.0 - p))); kh = fx.mix(1.42, k, min(1.0, 12.0 * max(0.0, p)));
gl = fx.gtanf(fx.sweep(11000.0, 7.2, min(0.0, p))); gh = fx.gtanf(fx.sweep(20.0, 8.0, max(0.0, p)));
// both filters step aside near the middle
off = min(1.0, 12.0 * abs(p));
edges = (fx.svfg(gl, kl) : _, !, !) : (fx.svfg(gh, kh) : !, !, _);
// "One knob, two filters": takes away the top on one side of the middle and the bottom on the other.
run = _ <: fx.mix(_, edges, off) : fx.bound2;
process = run, run : fx.out2(fx.levelK(14) - 0.6);
