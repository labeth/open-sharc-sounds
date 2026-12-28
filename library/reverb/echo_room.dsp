// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Echo Room";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Tape repeats that run into a room: the two in one block, as on old combined echo machines.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.echo_room";
declare tags "reverb,delay,tape,dub,sync";

fx = library("fx_reverb.lib");
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Time between repeats]", 330, 60, 1000, 1);
fb = fx.fbackK(12, 45);
space = hslider("[13]Space[style:knob][unit:%][tooltip:Echo only to reverb only]", 45, 0, 100, 1) * 0.01;
decay = fx.decayK(14, 2.2, 0.5, 8);
tone = hslider("[21]Tone[style:knob][unit:kHz][scale:log][tooltip:Treble of both]", 4.5, 1, 12, 0.1) * 1000.0;
drive = hslider("[22]Drive[style:knob][unit:%][tooltip:Record level]", 40, 0, 100, 1) * 0.01;
sync = fx.syncMenu(23);

d = fx.motor(110, float(fx.whole(fx.ms2s(fx.syncMs(sync, time, 1000.0)))));
  w = 9.0 * fx.rndlfo(8, 1.2) + 1.6 * fx.sinp(fx.phasor(6.3));
line = fx.echo(fx.record(drive) : fx.dls(49000, max(100.0, d + w)), fx.lp2(tone)
  : fx.hp1(80), fx.smo(fb));
tail = fx.tank8(4000, (907, 1063, 1237, 1433, 1657, 1901, 2179, 2503), 1, decay, 0.45, 2500, 6, 0.7,
  0.62, 0.8) : fx.cut2(110, tone);
toecho = fx.smo(min(1.0, 2.0 - 2.0 * space)); toroom = fx.smo(min(1.0, 2.0 * space));
// "Echoes and a room": echoes that fade, and a room around them.
wet = _ <: *(0.5), line <: (_, *(toecho) : !, _), (+ : *(toroom) <: tail)
  : \(e, l, r).(e + l, e + r);
process = fx.insert1(32, 0, wet);
