// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Touch Flanger";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A flanger that the picking moves: the harder you play, the shorter the delay.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.touch_flanger";
declare tags "flanger,envelope,dynamic";

fx = library("fx_line.lib");
sens = hslider("[11]Sens[style:knob][unit:dB][tooltip:Input gain of the detector]", 12, -6, 36, 0.5);
range = hslider("[12]Range[style:knob][unit:%][tooltip:How far the envelope moves the delay; negative reverses it]", 80, -100, 100, 1) * 0.01;
manual = hslider("[13]Manual[style:knob][unit:ms][scale:log][tooltip:Delay at rest]", 5, 0.5, 8, 0.01);
fback = hslider("[14]Feedback[style:knob][unit:%][tooltip:Resonance; negative gives a hollow tone]", 65, -92, 92, 1) * 0.01;
rel = hslider("[21]Release[style:knob][unit:ms][scale:log][tooltip:Return time after a note]", 250, 30, 2000, 1);

e = fx.mono : *(fx.db(sens)) : fx.env(3, rel) : min(1.0) : fx.lp1(12);
line(o, d, x) = x : (+ : fx.bound2) ~ (fx.dlc(1024, d - 1.0) : fx.lp1(9000) : *(fx.smo(fback)))
  : fx.dlc(1024, d);
// "Copy that follows your hand": a copy that comes very little later; how much depends on how hard you play.
fxd(x, y) = line(0, d, x), line(1, d, y)
  with { d = fx.clamp(12.0, 1000.0,
  fx.smo(fx.ms2s(manual)) * fx.xp2(-1.0 * fx.smo(range * room) * e(x, y)));
  // octaves at full Range: 3.5, or as many as there are to the shortest or the longest delay
  room = min(3.5, 1.442695 * abs(log(fx.ms2s(manual) / select2(range < 0.0, 12.0, 1000.0)))); };
process = fx.lifted(50, 1.0, 2.9, fxd);
