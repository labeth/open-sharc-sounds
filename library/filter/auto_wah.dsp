// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Auto Wah";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A wah moved by an oscillator, free or in time, with stereo offset.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.auto_wah";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,wah,sync";

fx = library("fx_tone.lib");
speed = fx.speedK(11, 1.8, 0.05, 12);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Range of the sweep]", 70, 0, 100, 1) * 0.01;
center = hslider("[13]Center[style:knob][unit:Hz][scale:log][tooltip:Middle of the sweep]", 850, 200, 3000, 1);
res = hslider("[14]Resonance[style:knob][unit:%][tooltip:Sharpness of the peak]", 60, 0, 100, 1) * 0.01;
wave = nentry("[21]Wave[style:menu{'Sine':0;'Triangle':1;'Square':2}][tooltip:Shape of the sweep]", 0, 0, 2, 1) : int;
spread = hslider("[22]Spread[style:knob][unit:%][tooltip:Sweep offset between left and right]", 0, 0, 100, 1) * 0.005;
sync = fx.syncMenu(23);

ph = fx.beat(fx.syncHz(sync, speed)); k = fx.res2k(0.8 * res);
// constant loudness: a narrow peak is raised
side(o) = fx.svfg(fx.gtanf(fx.sweep(fx.smo(center), fx.smo(1.5 * depth),
  fx.lfo(wave, fx.shift(o, ph)) : fx.lp1(30))), k) : *(0.3), *(1.5 * k + 0.25), ! :> fx.bound2;
process = fx.blend(100, -1.0, fx.evened(2.0, (side(0.0), side(fx.smo(spread)))));
