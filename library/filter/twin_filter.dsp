// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Twin Filter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A high-pass and a low-pass that open, close and wander together or against each other: a window onto the sound.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.twin_filter";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,dual,bandwidth,movement";

fx = library("fx_tone.lib");
center = hslider("[11]Center[style:knob][unit:Hz][scale:log][tooltip:Middle of the window]", 800, 100, 5000, 1);
width = hslider("[12]Width[style:knob][unit:oct][tooltip:Size of the window]", 2.5, 0.2, 8, 0.1);
res = hslider("[13]Resonance[style:knob][unit:%][tooltip:Peaks at both edges]", 45, 0, 100, 1) * 0.01;
move = hslider("[14]Move[style:knob][unit:oct][tooltip:Wandering of the window; Breathing and Random stop at half of Width, where its edges meet]", 1, 0, 3, 0.1);
sync = fx.syncMenu(23); speed = fx.syncHz(sync, fx.speedK(21, 0.25, 0.02, 8));
mode = nentry("[22]Motion[style:menu{'Together':0;'Breathing':1;'Random':2}][tooltip:The edges move in step, against each other or at random]", 0, 0, 2, 1) : int;

ph = fx.beat(speed); twice = fx.shift(ph, ph); a = fx.sinp(ph);
// the edges of a window that wanders against itself may meet, but not cross: nothing gets through between crossed ones
m = fx.lag(min(move, select2(mode > 0, 3.0, 0.5 * width)));
lo = (a, 0.0 - a, fx.rndwalk(3, twice)) : fx.sel(3, mode);
  hi = (a, a, fx.rndwalk(4, fx.shift(0.5, twice))) : fx.sel(3, mode);
edge(s, v) = fx.sweep(fx.lag(center), 1.0, s * fx.lag(0.5 * width) + m * v)
  : max(25.0);
k = fx.res2k(0.7 * res);
gl = fx.gtanf(edge(-1.0, lo)); gh = fx.gtanf(edge(1.0, hi));
window = (fx.svfg(gl, k) : !, !, _) : (fx.svfg(gh, k) : _, !, !);
process = fx.blend(100, -0.4, fx.evened(2.0, (window, window)));
