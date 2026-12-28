// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Dual Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two lines, left and right, the right one at a musical fraction of the left; each can feed the other.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.dual_delay";
declare tags "delay,stereo,rhythm";

fx = library("fx_line.lib");
time = fx.timeK(11, 500);
ratio = nentry("[12]Right[style:menu{'1/4':0;'1/3':1;'3/8':2;'1/2':3;'2/3':4;'3/4':5;'1/1':6;'Golden':7}][tooltip:Right time as a part of the left time]", 5, 0, 7, 1) : int;
fb = fx.fbackK(13, 40);
cross = hslider("[14]Cross[style:knob][unit:%][tooltip:Each side feeds the other instead of itself]", 20, 0, 100, 1) * 0.01;
hc = fx.highcutK(21, 7); lc = fx.lowcutK(22, 80);
bal = hslider("[23]Balance[style:knob][unit:%][tooltip:Left line to right line]", 50, 0, 100, 1) * 0.01;
sync = fx.syncMenu(24);

r = (0.25, 0.3333333, 0.375, 0.5, 0.6666667, 0.75, 1.0, 0.618034) : fx.sel(8, ratio);
ta = fx.timeS(sync, time);
rd(d) = fx.hopped(fx.LINE, fx.hop(d));
col = fx.colour(hc, lc);
c = fx.smo(cross); g = fx.smo(fb);
loop(ya, yb, x, y) = (x + g * fx.mix(ya, yb, c) : fx.bound2 : rd(ta) : col),
  (y + g * fx.mix(yb, ya, c) : fx.bound2 : rd(ta * r) : col);
// "Two echoes": two delays with a time each, which feed themselves and each other.
wet = (loop ~ (_, _)) : *(fx.smo(min(1.0, 2.0 - 2.0 * bal))), *(fx.smo(min(1.0, 2.0 * bal)));
process = fx.insert(30, 0, wet);
