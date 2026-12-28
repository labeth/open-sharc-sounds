// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Reverse Reverb";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The reverb grows instead of fading and stops at its loudest: a backward wash behind every note.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.reverse_reverb";
declare tags "reverb,reverse,swell,ambient";

fx = library("fx_reverb.lib");
// A rising pattern of taps through diffusers (finite, unless Repeat feeds it back).
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Length of the swell]", 700, 150, 1900, 1);
shape = hslider("[12]Shape[style:knob][unit:%][tooltip:Steady to steeply rising]", 60, 0, 100, 1) * 0.01;
smooth = hslider("[13]Smooth[style:knob][unit:%][tooltip:Blur between the reflections]", 80, 0, 100, 1) * 0.01;
fb = hslider("[14]Repeat[style:knob][unit:%][tooltip:Starts the swell again from its end]", 0, 0, 80, 1) * 0.01;
lc = fx.revlowK(21, 130); hc = fx.revhighK(22, 7);

t = fx.motor(60, fx.ms2s(time)); g = fx.smo(0.74 * smooth);
// tap places are irregular; the gain grows towards the end by the shape
place = (0.071, 0.163, 0.247, 0.352, 0.441, 0.548, 0.639, 0.751, 0.846, 0.953);
amp(i) = fx.smo(pow(10.0, -1.9 * shape * (1.0 - fx.take(i, place))) * (0.34 + 0.22 * shape)) * (1.0
  - 2.0 * (int(i / 2) % 2));
tap(i) = fx.dls(fx.LINE, t * fx.take(i, place)) : *(amp(i));
side(o, x) = x <: par(i, 5, tap(2 * i + o)) :> _;
// "Blur": three loops in a row, which spread every click over a moment.
blur(a, b, c) = fx.apd(512, a, g) : fx.apd(1024, b, g) : fx.apd(2000, c, g);
// "Room that swells": lets the room get louder and then stop, as if it ran backwards.
swell(x) = loop ~ _ : !, side(0), side(1)
  with { loop(y) = x + fx.smo(fb) * y <: fx.dls(fx.LINE, t), _, _; };
process = fx.insert1(42, 0,
  (blur(281, 653, 977) : swell : blur(97, 397, 1249), blur(89, 431, 1151) : fx.cut2(lc, hc)));
