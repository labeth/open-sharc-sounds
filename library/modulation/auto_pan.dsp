// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Auto Pan";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Moves the sound between left and right at constant power, with a choice of path.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.auto_pan";
declare tags "pan,stereo,sync";

fx = library("fx_line.lib");
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:Trips per second]", 0.6, 0.05, 12, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:How far to the sides]", 80, 0, 100, 1) * 0.01;
wave = nentry("[13]Wave[style:menu{'Sine':0;'Triangle':1;'Square':2;'Random':3}][tooltip:Path between the sides]", 0, 0, 3, 1) : int;
dopp = hslider("[14]Doppler[style:knob][unit:%][tooltip:Time difference between the ears]", 20, 0, 100, 1) * 0.01;
sync = fx.syncMenu(15);

hz = fx.syncHz(sync, speed); ph = fx.beat(hz);
l = select2(wave > 2, fx.lfo(min(2, wave), ph), fx.rndwalk(3, fx.beat(2.0 * hz))) * fx.smo(depth)
  : fx.lp1(30);
gain(s) = fx.sinp(0.125 * (1.0 + s) : fx.clamp(0.0, 0.25)) * 1.41421;      // sine/cosine law
// "One ear": sound that moves away comes a little later.
ear(s) = fx.dlc(64, 2.0 + 15.0 * fx.smo(dopp) * (1.0 - s));
process = (_, _ : \(a, b).(a, b, a + b) : \(a, b, m).(fx.mix(a, 0.5 * m, w), fx.mix(b, 0.5 * m, w))
  with { w = fx.smo(depth); }) : (ear(0.0 - l) : *(gain(0.0 - l))), (ear(l) : *(gain(l)))
  : fx.out2(fx.levelK(16));
