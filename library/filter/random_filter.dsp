// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Random Filter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A new filter position at every beat of a clock: the bubbling of a sample-and-hold.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.random_filter";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,random,sample-hold,sync";

fx = library("fx_tone.lib");
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:New positions per second]", 6, 0.3, 20, 0.01);
range = hslider("[12]Range[style:knob][unit:oct][tooltip:How far the positions are apart]", 3.5, 0, 6, 0.1);
center = hslider("[13]Center[style:knob][unit:Hz][scale:log][tooltip:Middle of the positions]", 900, 150, 4000, 1);
res = hslider("[14]Resonance[style:knob][unit:%][tooltip:Sharpness of the filter]", 65, 0, 100, 1) * 0.01;
glide = hslider("[21]Glide[style:knob][unit:ms][scale:log][tooltip:Slide between positions]", 5, 2, 300, 1);
type = nentry("[22]Type[style:menu{'Low Pass':0;'Band Pass':1;'High Pass':2}][tooltip:Kind of filter]", 1, 0, 2, 1) : int;
wide = checkbox("[23]Stereo[tooltip:Left and right take different positions]");
sync = fx.syncMenu(24);

ph = fx.beat(fx.syncHz(sync, speed)); tick = ph < ph';
pos(seed) = fx.noise(seed) : fx.hold(tick) : fx.smoms(glide);
p1 = pos(11); p2 = fx.mix(p1, pos(12), fx.smo(float(wide)));
// "Jumping filter": a filter whose limit goes to a new place by chance.
side(p) = fx.svftype(type, fx.gtanf(fx.sweep(fx.smo(center), fx.smo(0.5 * range), p)),
  fx.res2k(0.85 * res)) : *(fx.smo(1.7 * fx.svfeven(type))) : fx.bound2;
// One place lets much of the playing through and the next little of it: the loudness is held, whatever is drawn.
process = fx.blend(100, -1.7, fx.evened(4.0, (side(p1), side(p2))));
