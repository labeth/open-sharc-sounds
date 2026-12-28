// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Ping Pong Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Repeats jump from side to side.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.ping_pong_delay";
declare tags "delay,stereo,sync";

fx = library("fx_line.lib");
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Time between repeats]", 300, 20, 1000, 1);
fb = fx.fbackK(12, 50);
hc = fx.highcutK(13, 6); lc = fx.lowcutK(21, 90);
sync = fx.syncMenu(14);
width = hslider("[22]Width[style:knob][unit:%][tooltip:How far the repeats go to the sides]", 100, 0, 100, 1) * 0.01;
swing = hslider("[23]Swing[style:knob][unit:%][tooltip:Makes the first side longer]", 0, 0, 50, 1) * 0.01;

ms = fx.syncMs(sync, time, 1000.0);
rd(k) = fx.hopped(fx.LINE, fx.hop(fx.ms2s(ms * k)));
col = fx.colour(hc, lc);
g = fx.smo(fb);
// "Echoes from side to side": the echo on the left feeds the one on the right, and that one the left again.
// left feeds right at unity, right feeds left with the feedback (first repeat on the left)
wet(x) = loop ~ _ : (!, _, _)
  with { loop(r) = b, a, b
  with { a = fx.bound2(x + g * r) : rd(1.0 + 0.66 * swing) : col; b = a : rd(1.0 - 0.66 * swing); };
  };
// "Width": moves the two sides closer together or further apart.
out(a, b) = fx.mix(m, a, w), fx.mix(m, b, w) with { m = 0.6 * (a + b); w = fx.smo(width); };
process = fx.insert1(32, 0, (wet : out));
