// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Classic Chorus";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "One modulated delay per side with a triangle sweep, the right side up to a quarter cycle apart.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.classic_chorus";
declare tags "chorus,stereo,sync";

fx = library("fx_line.lib");
speed = fx.speedK(11, 0.8, 0.05, 10);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Amount of pitch movement]", 45, 0, 100, 1) * 0.01;
tone = fx.toneK(13, 9);
spread = hslider("[14]Spread[style:knob][unit:%][tooltip:Sweep offset between left and right]", 100, 0, 100, 1) * 0.0025;
delay = hslider("[21]Delay[style:knob][unit:ms][tooltip:Shortest delay]", 7, 2, 14, 0.1);
sync = fx.syncMenu(22);

hz = fx.syncHz(sync, speed);
ph = fx.beat(hz);
// the pitch movement stays constant over the speed: the travel shrinks as the speed rises
travel = fx.smo(depth * min(3.4, 3.2 / hz));
// "Swaying copy": a copy that comes a little later, and whose pitch sways.
voice(o) = fx.dlc(1024, fx.ms2s(fx.smo(delay) + travel * (1.0 + fx.trip(fx.shift(fx.smo(o), ph)))))
  : fx.lp2(tone);
process = fx.lifted(50, 1.5, 2.2, (voice(0.0), voice(spread)));
