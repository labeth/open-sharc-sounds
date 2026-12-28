// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Filter Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A resonant filter inside the loop, moved by a slow oscillator or by your picking. A new time glides.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.filter_delay";
declare tags "delay,filter,sweep,sync";

fx = library("fx_line.lib");
time = fx.timeK(11, 400); fb = fx.fbackK(12, 60);
cut = hslider("[13]Filter[style:knob][unit:Hz][scale:log][tooltip:Centre of the filter]", 900, 150, 6000, 1);
sweep = hslider("[14]Sweep[style:knob][unit:%][tooltip:Range of the slow sweep]", 45, 0, 100, 1) * 0.01;
rate = hslider("[21]Rate[style:knob][unit:Hz][scale:log][tooltip:Speed of the sweep]", 0.25, 0.03, 8, 0.01);
res = hslider("[22]Resonance[style:knob][unit:%][tooltip:Sharpness of the filter; much of it leaves a low-pass or high-pass fewer repeats]", 45, 0, 100, 1) * 0.01;
type = nentry("[23]Type[style:menu{'Low Pass':0;'Band Pass':1;'High Pass':2}][tooltip:Kind of filter]", 1, 0, 2, 1) : int;
touch = hslider("[24]Touch[style:knob][unit:%][tooltip:Picking opens the filter]", 0, 0, 100, 1) * 0.01;
sync = fx.syncMenu(25);

e(x) = x : fx.env(4, 250) : *(4.0) : min(1.0);
k = 1.41 - 1.05 * res : fx.smo;
g(x) = fx.gtanf(fx.sweep(fx.smo(cut), 1.0, 1.8 * fx.smo(sweep) * fx.sinp(fx.phasor(rate))
  + 2.5 * fx.smo(touch) * e(x)));
low = fx.smo(float(type == 0)); high = fx.smo(float(type == 2));
// gains bring each output's peak to 1, so the loop cannot grow
flt(g, x) = x : fx.svfg(g, k)
  : \(l, b, h).((l * low + h * high) * min(1.0, k * 0.95) + b * k * (1.0 - low - high));
line(g) = fx.echo(fx.dls(fx.LINE, fx.motor(80, fx.timeS(sync, time))), flt(g) : fx.hp1(40), fx.smo(fb));
// "Filtered echoes": echoes that go through a filter, which moves by itself and with how hard you play.
wet(x, y) = line(c, x), line(c, y) with { c = g(x + y); };
process = fx.insert(42, 1.0, wet);
