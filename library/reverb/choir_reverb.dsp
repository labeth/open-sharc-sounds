// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Choir Reverb";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The tail sings: three formant bands glide between vowels while it fades.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.choir_reverb";
declare tags "reverb,vowel,ambient,filter";

fx = library("fx_reverb.lib");
decay = fx.decayK(11, 5, 1, 16);
vowel = hslider("[12]Vowel[style:knob][unit:%][tooltip:From oo over ah to ee]", 45, 0, 100, 1) * 0.01;
move = hslider("[13]Move[style:knob][unit:%][tooltip:How far the vowel glides by itself]", 50, 0, 100, 1) * 0.01;
rate = hslider("[14]Rate[style:knob][unit:Hz][scale:log][tooltip:Speed of the glide]", 0.15, 0.02, 4, 0.01);
sing = hslider("[21]Sing[style:knob][unit:%][tooltip:Plain tail to clear vowels]", 75, 0, 100, 1) * 0.01;
pre = fx.predelayK(22, 20); hc = fx.revhighK(23, 7);

v = fx.clamp(0.0, 1.0, fx.smoms(30, vowel) + 0.5 * fx.smo(move) * fx.sinp(fx.phasor(rate)));
sg = fx.smo(sing);
// "Sing a vowel": lifts the ranges by which we know a vowel, so that the room sings.
// each side sings for itself, so that nothing of the vowel is lost when the sides are added up
voice(x) = fx.mix(x, fx.vowels(v, 0.14, x), sg);
// "Tail of the room": eight delays that feed one another until they are too quiet to hear.
tail = fx.tank8(8100, (1741, 2017, 2333, 2689, 3083, 3539, 4049, 4639), 1.1, decay, 0.6, 3500, 16,
  0.4, 0.68, 1.7);
process = fx.insert(38, -4.0, (fx.predelay(pre) : tail : voice, voice : fx.cut2(110, hc)));
