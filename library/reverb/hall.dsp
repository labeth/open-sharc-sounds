// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Hall";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A concert hall: early pattern, a tail that builds up, bass that lasts longer than treble, gentle movement. Duck holds it back while you play.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.hall";
declare tags "reverb,hall,stereo,dynamic,lead";

fx = library("fx_reverb.lib");
// Early reflections by image sources (J. B. Allen, D. A. Berkley, JASA 65, 1979): hall 31 x 19 x
// 13 m, source at 6, 8.5, 1.6 m, microphones at 17, 7, 4 and 17, 12.5, 4 m, walls that return 0.85.
decay = fx.decayK(11, 2.4, 0.6, 10); size = fx.sizeK(12, 100);
damp = fx.dampK(13, 50); pre = fx.predelayK(14, 22);
mod = hslider("[21]Mod[style:knob][unit:%][tooltip:Slow movement in the tail]", 35, 0, 100, 1) * 0.01;
first = hslider("[22]Early[style:knob][unit:%][tooltip:Level of the first reflections]", 40, 0, 100, 1) * 0.01;
lc = fx.revlowK(23, 90); hc = fx.revhighK(24, 8);
duck = fx.duckK(31); sens = fx.ducksensK(32); rel = fx.duckrelK(33);

s = fx.smoms(150, size); e = fx.smo(first);
el = fx.early(4000, 4, (151, 1091, 1653, 1931), (0.776, 0.504, 0.417, 0.384), s) : *(e);
er = fx.early(4000, 4, (144, 1181, 1612, 1737), (0.783, 0.498, 0.433, 0.354), s) : *(e);
tail = fx.tank8(8100, (1607, 1901, 2203, 2551, 2963, 3389, 3823, 4397), size, decay,
  fx.damp2hr(damp), 2500, fx.smo(mod * 22.0), 0.55, 0.65, 1.3);
wet = fx.predelay(pre) <: tail, (fx.mono <: el, er) :> fx.cut2(lc, hc);
process = fx.insert(28, 0, fx.ducked(34, duck, sens, rel, wet));
