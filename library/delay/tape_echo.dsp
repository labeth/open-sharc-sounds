// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Tape Echo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A loop of tape: uneven speed, a warm bend on the way in, less treble and a small bass bump on every pass; a new time glides like a changed motor speed.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.tape_echo";
declare tags "delay,tape,vintage";

fx = library("fx_line.lib");
// As in a real machine, the speed variation, the record saturation and the heads' response all sit
// inside the loop, so every repeat wears a little more.
time = fx.timeK(11, 380); fb = fx.fbackK(12, 42);
wow = hslider("[13]Wow Flutter[style:knob][unit:%][tooltip:Uneven tape speed]", 30, 0, 100, 1) * 0.01;
drive = hslider("[14]Drive[style:knob][unit:%][tooltip:Record level]", 35, 0, 100, 1) * 0.01;
age = hslider("[21]Age[style:knob][unit:%][tooltip:Wear of tape and heads: less treble]", 40, 0, 100, 1) * 0.01;
bass = hslider("[22]Bump[style:knob][unit:dB][tooltip:Bass bump of the heads]", 1.5, 0, 4, 0.1);
sync = fx.syncMenu(23);

d = fx.motor(110, fx.timeS(sync, time));
w = fx.smo(wow);
speedvar = w * w * (46.0 * fx.rndlfo(7, 1.1) + 22.0 * fx.sinp(fx.phasor(0.63)))
  + w * (2.2 * fx.sinp(fx.phasor(7.1)) + 1.6 * fx.rndlfo(9, 17.0));
head = fx.lp2(9500.0 * pow(0.22, age)) : fx.bell(95, 0.9, fx.db(bass)) : fx.hp1(45);
// "Tape echoes": echoes that get darker and rounder each time, as on a worn tape.
line = fx.echo(fx.record(drive) : fx.dlc(fx.LINE, max(100.0, d + speedvar)), head,
  fx.smo(fb * fx.db(-0.95 * bass)));
process = fx.insert1(30, 0, (line <: _, _));
