// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Classic Flanger";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Short swept delay with feedback of either sign; the sweep is exponential, so it moves evenly for the ear.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.classic_flanger";
declare tags "flanger,stereo,sync";

fx = library("fx_line.lib");
speed = fx.speedK(11, 0.22, 0.02, 8);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Range of the sweep, to 20 ms at most]", 75, 0, 100, 1) * 0.01;
manual = hslider("[13]Manual[style:knob][unit:ms][scale:log][tooltip:Shortest delay]", 0.6, 0.2, 5, 0.01);
fback = hslider("[14]Feedback[style:knob][unit:%][tooltip:Resonance; negative gives a hollow tone]", 55, -92, 92, 1) * 0.01;
spread = hslider("[21]Spread[style:knob][unit:%][tooltip:Sweep offset between left and right]", 40, 0, 100, 1) * 0.005;
damp = fx.damp2hz(fx.dampK(22, 20));
sync = fx.syncMenu(23);

ph = fx.beat(fx.syncHz(sync, speed));
// octaves from Manual up: 3.6, or as many as the line has room for, so that the sweep never stands at its end
dep = fx.smo(depth * min(3.6, 1.442695 * log(980.0 / fx.ms2s(manual)))); m0 = fx.smo(fx.ms2s(manual)); fb = fx.smo(fback);
line(o) = (+ : fx.bound2)
  ~ (fx.dlc(1024, m0 * fx.xp2(dep * fx.uni(fx.trip(fx.shift(o, ph)))) - 1.0) : fx.lp1(damp)
  : *(fb));
// "Sweeping copy": a copy that comes very little later, now more and now less. Beside the sound itself it whooshes.
tap(o, x) = x : line(o) : fx.dlc(1024, m0 * fx.xp2(dep * fx.uni(fx.trip(fx.shift(o, ph)))));
process = fx.lifted(50, 1.0, 2.1, (tap(0.0), tap(fx.smo(spread))));
