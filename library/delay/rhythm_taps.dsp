// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Rhythm Taps";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Four play heads placed as a rhythm along one line, spread over the stereo field; the whole figure repeats, and the heads glide to a new time.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.rhythm_taps";
declare tags "delay,multi-tap,rhythm,sync";

fx = library("fx_line.lib");
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Length of the whole figure]", 1000, 100, 2000, 1);
pat = nentry("[12]Pattern[style:menu{'Even':0;'Swing':1;'Dotted':2;'Tresillo':3;'Rush':4;'Slow Down':5}][tooltip:Places of the four taps]", 3, 0, 5, 1) : int;
fb = fx.fbackK(13, 30);
shape = hslider("[14]Shape[style:knob][unit:%][tooltip:Below 0 the taps fade out, above 0 they grow]", -40, -100, 100, 1) * 0.01;
spread = hslider("[21]Spread[style:knob][unit:%][tooltip:Taps across the stereo field]", 70, 0, 100, 1) * 0.01;
hc = fx.highcutK(22, 7);
sync = fx.syncMenu(23);

p1 = (0.25, 0.1666667, 0.1875, 0.1875, 0.5, 0.125) : fx.sel(6, pat);
p2 = (0.5, 0.5, 0.375, 0.375, 0.75, 0.3125) : fx.sel(6, pat);
p3 = (0.75, 0.6666667, 0.5625, 0.5, 0.875, 0.5833333) : fx.sel(6, pat);
d = fx.timeS(sync, time);
// tap k = 0..3 has the level flat + k * rise
fall = 0.28 * min(0.0, shape); grow = 0.28 * max(0.0, shape);
flat = fx.lag(0.62 * (1.0 - 3.0 * grow)); rise = fx.lag(0.62 * (fall + grow));
s = fx.lag(spread);
// "Echoes in a rhythm": several echoes of one sound, each at a beat of its own.
wet(x) = loop ~ _ : (!, _, _)
with { loop(y) = d4, l, r
  with { w = fx.bound2(x + fx.lag(fb) * y) : fx.lp1(hc) : fx.hp1(60);
    t(p) = fx.dlg(fx.LINE, fx.motors(60, d * p), w); d1 = t(p1); d2 = t(p2); d3 = t(p3); d4 = t(1.0);
    middle = flat * (d1 + d2 + d3 + d4) + rise * (d2 + 2.0 * d3 + 3.0 * d4);
    side = s * (flat * (d1 - d2 + 0.5 * (d3 - d4)) + rise * (d3 - d2 - 1.5 * d4));
    l = middle + side; r = middle - side; }; };
process = fx.insert1(30, 0, wet);
