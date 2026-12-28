// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Hold Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A stereo delay whose Hold switch closes the loop: the last repeat plays on while you play over it.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.hold_delay";
declare tags "delay,freeze,loop,ambient";

fx = library("fx_line.lib");
time = fx.timeK(11, 900); fb = fx.fbackK(12, 40);
hold = checkbox("[13]Hold[hold:1][tooltip:Play first: repeats the last stretch until switched off]");
over = checkbox("[14]Overdub[tooltip:While holding, new notes join at reduced loop level]");
hc = fx.highcutK(21, 8);
sync = fx.syncMenu(22);

h = fx.smoms(15, float(hold)); o = fx.smo(float(over));
inp = 1.0 - h * (1.0 - o); g = fx.mix(fx.smo(fb), 1.0 - 0.12 * o, h);
// while holding, the loop is a plain copy: no filter and no limiter, so nothing wears off
into(v) = fx.mix(fx.bound2(v), fx.clamp(-2.0, 2.0, v), h);
pass = into : fx.hopped(fx.LINE, fx.hop(fx.timeS(sync, time)))
  <: fx.mix(fx.colour(hc, 40), _, h);
// "Echoes that can be held": repeats the sound, and keeps on repeating it for as long as it is held.
line(x) = loop ~ _ with { loop(y) = pass(x * inp + g * y); };
process = fx.insert(38, -1.0, (line, line));
