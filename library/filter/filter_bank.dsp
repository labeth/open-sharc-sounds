// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Filter Bank";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Eight fixed bands that open and close in a pattern and alternate between the sides: a chord becomes a machine.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.filter_bank";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,rhythm,stereo,vocoder,sync";

fx = library("fx_tone.lib");
pat = nentry("[11]Pattern[style:menu{'Climb':0;'Pairs':1;'Halves':2;'Checker':3;'Random':4}][tooltip:Which bands sound together]", 1, 0, 4, 1) : int;
speed = hslider("[12]Speed[style:knob][unit:Hz][scale:log][tooltip:Steps per second]", 6, 0.3, 20, 0.01);
depth = hslider("[13]Depth[style:knob][unit:%][tooltip:How far closed bands go down]", 90, 0, 100, 1) * 0.01;
soft = hslider("[14]Soft[style:knob][unit:ms][scale:log][tooltip:Fade of the bands]", 20, 2, 400, 1);
wide = hslider("[21]Spread[style:knob][unit:%][tooltip:Bands alternate between left and right]", 70, 0, 100, 1) * 0.01;
sync = fx.syncMenu(22);

n = fx.steps(8, fx.syncHz(sync, speed) * 0.125) : _, !;
// the bands that are open in step n, as the bits of a number
dice = fx.hold(n != n', int(128.0 + 127.0 * fx.noise(20)));
open = (1 << n, 17 << (n & 3), select2(n & 1, 15, 240), select2(n & 1, 85, 170), dice)
  : fx.sel(5, pat);
on(i) = float((open >> i) & 1);
gain(i) = 1.0 - fx.smo(depth) * (1.0 - fx.glide(0.4 * soft, soft, on(i)));
// centres from 110 Hz to 6.2 kHz, 0.83 octaves apart; Q 1.7 lets neighbours meet at half power
band(i) = fx.bpq(110.0 * pow(2.0, 0.83 * i), 1.7) : *(gain(i));
// "Eight bands": cuts the sound into eight ranges, and opens and closes them in a pattern.
wet = _ <: par(i, 8, band(i)) :> fx.spread2(fx.smo(wide));
process = fx.blend1(100, 2.8, wet);
