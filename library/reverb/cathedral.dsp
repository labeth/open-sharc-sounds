// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Cathedral";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Stone and height: a slow onset and a very long tail in which the bass stays and the treble is lost to the air.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.cathedral";
declare tags "reverb,large,long";

fx = library("fx_reverb.lib");
decay = fx.decayK(11, 6.5, 2, 20); size = fx.sizeK(12, 110);
damp = fx.dampK(13, 65); pre = fx.predelayK(14, 45);
onset = hslider("[21]Onset[style:knob][unit:%][tooltip:How slowly the tail builds up]", 60, 0, 100, 1) * 0.01;
lc = fx.revlowK(22, 110); hc = fx.revhighK(23, 5.5);
mod = hslider("[24]Mod[style:knob][unit:%][tooltip:Slow movement in the tail]", 30, 0, 100, 1) * 0.01;

g = fx.smo(0.3 + 0.42 * onset);
// "Spread it out": spreads each sound over a tenth of a second.
// long allpasses before the tank spread each sound over a tenth of a second and more
slowin(a, b) = fx.apd(4000, a, g) : fx.apd(4000, b, g);
// "Tail of the room": eight long delays that feed one another until they are too quiet to hear.
tail = fx.tank8(16000, (3203, 3701, 4337, 5003, 5801, 6709, 7703, 8887), size, decay,
  fx.damp2hr(damp), 2000, fx.smo(mod * 34.0), 0.33, 0.6, 1.7);
process = fx.insert(28, 0,
  (fx.predelay(pre) : slowin(2111, 3329), slowin(1999, 3539) : tail : fx.cut2(lc, hc)));
