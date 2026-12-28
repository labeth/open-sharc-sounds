// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Smear Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Diffusers inside the loop blur each repeat more than the last: from echo to a wash without a reverb. A new time glides there.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.smear_delay";
declare tags "delay,diffuse,ambient,sync";

fx = library("fx_line.lib");
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Time between repeats]", 480, 50, 2000, 1); fb = fx.fbackK(12, 55);
smear = hslider("[13]Smear[style:knob][unit:%][tooltip:How much each pass blurs]", 65, 0, 100, 1) * 0.01;
hc = fx.highcutK(14, 5); lc = fx.lowcutK(21, 100);
mod = hslider("[22]Mod[style:knob][unit:%][tooltip:Slow movement in the blur]", 25, 0, 100, 1) * 0.01;
sync = fx.syncMenu(23);

g = fx.lag(0.7 * smear); m = fx.lag(mod * 36.0) * fx.sinp(fx.phasor(0.7));
diff(0) = fx.apd(512, 241, g) : fx.apd(1024, 557, g) : fx.apd(1024, 811, g);
diff(1) = fx.apd(512, 263, g) : fx.apd(1024, 523, g) : fx.apd(1024, 857, g);
// on average a sound is as long in an allpass as its line, whatever the coefficient: about 1625 samples
d = fx.motor(80, max(200.0, fx.timeS(sync, time) - 1625.0));
// "Smeared echoes": echoes that get softer and more blurred each time.
line(i) = fx.echo(fx.dls(fx.LINE, d + select2(i, m, 0.0 - m)),
  diff(i) : fx.colour(hc, lc), fx.lag(fb));
process = fx.insert(34, 0, (line(0), line(1)));
