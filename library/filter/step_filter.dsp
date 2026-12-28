// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Step Filter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Eight filter positions in a row, in time: from a gentle pulse to a sequenced synthesizer.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.step_filter";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,sequencer,rhythm,sync";

fx = library("fx_tone.lib");
pat = nentry("[11]Pattern[style:menu{'Up':0;'Down':1;'Zigzag':2;'Pulse':3;'Accent':4;'Scatter':5}][tooltip:Order of the eight positions]", 5, 0, 5, 1) : int : max(0) : min(5);
speed = hslider("[12]Speed[style:knob][unit:Hz][scale:log][tooltip:Two steps per cycle]", 3, 0.2, 10, 0.01);
range = hslider("[13]Range[style:knob][unit:oct][tooltip:Distance from the lowest to the highest position]", 3.5, 0, 6, 0.1);
low = hslider("[14]Low[style:knob][unit:Hz][scale:log][tooltip:Lowest position]", 220, 60, 1500, 1);
res = hslider("[21]Resonance[style:knob][unit:%][tooltip:Sharpness of the filter]", 60, 0, 100, 1) * 0.01;
glide = hslider("[22]Glide[style:knob][unit:ms][scale:log][tooltip:Slide between positions]", 8, 2, 300, 1);
sync = fx.syncMenu(23);

table = waveform{0,1,2,3,4,5,6,7, 7,6,5,4,3,2,1,0, 0,5,1,6,2,7,3,6, 7,0,7,0,7,0,7,0,
  7,2,2,5,2,2,6,3, 3,7,1,5,0,6,2,4};
step = fx.steps(8, fx.syncHz(sync, speed) * 0.25) : _, !;
u = table, min(47, pat * 8 + step) : rdtable : float : /(7.0) : fx.smoms(glide);
g = fx.gtanf(fx.sweep(fx.lag(low), fx.lag(range), u));
// "Filter in steps": a filter whose limit goes to the next place with each beat.
flt = fx.ladder(g, fx.lag(3.6 * res)) : *(fx.lag(1.0 + 1.6 * res));
process = fx.blend1(100, 1.5, (flt <: _, _));
