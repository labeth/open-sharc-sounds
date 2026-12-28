// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Lofi Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Early digital repeats: low sample rate, few bits, and every pass loses more.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.lofi_delay";
declare tags "delay,digital,lofi,crunch";

fx = library("fx_line.lib");
time = fx.timeK(11, 360); fb = fx.fbackK(12, 45);
rate = hslider("[13]Rate[style:knob][unit:kHz][scale:log][tooltip:Sample rate of the memory]", 9, 1.5, 32, 0.1) * 1000.0;
bits = hslider("[14]Bits[style:knob][unit:bit][tooltip:Resolution of the memory]", 9, 4, 14, 0.1);
smooth = hslider("[21]Smooth[style:knob][unit:%][tooltip:Filters around the converter: 0 leaves all aliasing]", 50, 0, 100, 1) * 0.01;
jit = hslider("[22]Jitter[style:knob][unit:%][tooltip:Unsteady clock]", 10, 0, 100, 1) * 0.01;
sync = fx.syncMenu(23);

ph = fx.phasor(rate * (1.0 + 0.3 * fx.smo(jit) * fx.noise(3))); tick = ph <= ph';
fc = min(18000.0, rate * (1.5 - 1.08 * smooth));
conv = fx.lp2(fc) : fx.hold(tick) : fx.compand(bits) : fx.lpq(fc, 0.541) : fx.lpq(fc, 1.307) : fx.hp1(50);
// "Rough echoes": echoes that get coarser each time, as in an old digital box.
line = fx.echo(conv : fx.hopped(fx.LINE, fx.hop(fx.timeS(sync, time))), _, fx.smo(fb));
process = fx.insert1(34, 0, (line <: _, _));
