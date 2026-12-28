// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Reverse Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Plays each stretch of the last moments backwards, with overlapping windows so that there is no gap.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.reverse_delay";
declare tags "delay,reverse,ambient,sync";

fx = library("fx_line.lib");
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Length of a reversed piece]", 550, 100, 980, 1);
fb = hslider("[12]Feedback[style:knob][unit:%][tooltip:Reversed again: every second repeat runs forwards]", 25, 0, 90, 1) * 0.01;
hc = fx.highcutK(13, 6); lc = fx.lowcutK(21, 80);
sync = fx.syncMenu(14);
edge = hslider("[22]Edge[style:knob][unit:%][tooltip:Long to short cross-fade of the pieces]", 60, 0, 100, 1) * 0.01;

w = fx.ms2s(fx.syncMs(sync, time, 990.0));
k = fx.smo(1.0 + 7.0 * edge);
// Two readers half a piece apart; a piece of w samples is read at speed -1: the delay grows by 2 per sample. The gains
// add up to 1: trapezoids with sloped edges.
rd(x) = fx.turns(0.5 * w) : \(c, t, h, q).(fx.mix(back(c + q), back(c), fx.clamp(0.0, 1.0, 0.5 + k * (t - 0.5))))
with { back(age) = fx.dli(fx.LINE, 2.0 * age, x); };
// "Backward echoes": plays what you have just played backwards, and lets it fade.
line = fx.echo(rd, fx.colour(hc, lc), fx.smo(fb));
process = fx.insert1(45, -2.0, (line <: _, _));
