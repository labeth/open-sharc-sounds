// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Cloud";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "An almost endless diffuse field without echoes or walls: long moving allpasses in a ring.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.cloud";
declare tags "reverb,ambient,huge,pad";

fx = library("fx_reverb.lib");
// Allpasses in a ring after W. G. Gardner, "Reverberation algorithms", in "Applications of Digital
// Signal Processing to Audio and Acoustics", 1998 (nested and cascaded allpass loops).
decay = fx.decayK(11, 9, 2, 40);
bloom = hslider("[12]Bloom[style:knob][unit:%][tooltip:How slowly the cloud forms]", 65, 0, 100, 1) * 0.01;
mod = hslider("[13]Drift[style:knob][unit:%][tooltip:Movement of the pitch inside the cloud]", 45, 0, 100, 1) * 0.01;
damp = fx.dampK(14, 40);
lc = fx.revlowK(21, 130); hc = fx.revhighK(22, 7);

g = 0.52; a = fx.smo(mod * 28.0);
ph = fx.phasor(0.21); pj = fx.phasor(0.34);
// "Two waves": lets the sound into the room twice, one after the other.
// the cloud forms while the sound enters the ring in two waves, the second one stronger
form(d, x) = fx.mix(x, 0.5 * (x @ d) + 0.85 * (x @ (2 * d)), fx.smo(bloom));
// four segments of two allpasses and a delay; the ring is 24 300 samples long
seg(d1, d2, d3, o, p) = fx.apn(8000, d1, g, air)
  : fx.apm(8000, d2 + a * (1.0 + fx.sinp(fx.shift(o, p))), g) : @(d3);
air = fx.lo1(3500, 1.0, fx.smo(1.0 - 0.94 * damp));                // the highs die in the allpasses too
// the allpasses' own ringing adds about 0.7 s; Damp shortens the middle too, which the ring makes up for
held = decay / (1.0 - min(0.35, 0.022 * damp * decay));
loss = *(fx.smo(fx.g60(12150.0, held - 0.7))) : fx.hp1(8);
// "Ring of the room": long delays in a circle, which hold the sound for seconds.
ring(x, y) = loop ~ _ : (!, _, _)
with { loop(z) = b2, (a1 * 0.8 + b1 * 0.55), (b2 * 0.8 - a2 * 0.55)
  with { a1 = fx.bound2(z + x) : seg(1931, 2699, 1013, 0.0, ph);
    a2 = a1 : loss : seg(2287, 3301, 809, 0.25, pj);
         b1 = a2 + y : seg(2083, 2897, 1151, 0.5, ph);
           b2 = b1 : loss : seg(1777, 3469, 907, 0.75, pj); }; };
lv = fx.smo(1.8 * fx.tailnorm(decay));
process = fx.insert(34, 0,
  ((fx.diff4(0, 0.6) : form(4801)), (fx.diff4(1, 0.6) : form(5501)) : ring : *(lv), *(lv) : fx.cut2(lc, hc)));
