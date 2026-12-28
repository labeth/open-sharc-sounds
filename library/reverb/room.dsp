// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Room";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A furnished room: the first reflections of a box-shaped space, then a short dense tail.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.room";
declare tags "reverb,room,natural";

fx = library("fx_reverb.lib");
// Early reflections by image sources (J. B. Allen, D. A. Berkley, JASA 65, 1979): room 6.1 x 4.7 x
// 2.9 m, source at 2.2, 1.6, 1.1 m, microphones at 3.9, 2.9, 1.5 and 3.9, 3.5, 1.2 m, walls that
// return 0.8 of the pressure; samples and gains relative to the direct sound.
decay = fx.decayK(11, 0.6, 0.15, 2.5); size = fx.sizeK(12, 80);
damp = fx.dampK(13, 45);
first = hslider("[14]Early[style:knob][unit:%][tooltip:Level of the first reflections]", 60, 0, 100, 1) * 0.01;
pre = fx.predelayK(21, 5); lc = fx.revlowK(22, 90); hc = fx.revhighK(23, 9);

s = fx.smoms(150, size); e = fx.smo(first);
// "Walls on the left": six single echoes, very close together.
el = fx.early(1000, 6, (167, 234, 371, 423, 504, 570), (0.517, 0.452, 0.361, 0.335, 0.241, 0.279), s)
  : *(e);
// "Walls on the right": six others, so that both sides differ.
er = fx.early(1000, 6, (123, 249, 290, 366, 454, 537), (0.594, 0.471, 0.441, 0.316, 0.282, 0.319), s)
  : *(e);
// "Tail of the room": eight short delays that feed one another until they are too quiet to hear.
// the diffusers ring for about 0.04 s more
tail = fx.tank8(2400, (521, 593, 677, 769, 881, 1009, 1153, 1301), size, decay - 0.04, fx.damp2hr(damp),
  3500, 5, 0.8, 0.6, 0.8);
process = fx.insert(28, 0, (fx.predelay(pre) <: tail, (fx.mono <: el, er) :> fx.cut2(lc, hc)));
