// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Ambience";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Only the air around the sound: many short reflections without a tail, for a dry signal that should not sound dry.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.ambience";
declare tags "reverb,short,natural,subtle";

fx = library("fx_reverb.lib");
size = fx.sizeK(11, 70);
bright = hslider("[12]Bright[style:knob][unit:%][tooltip:Treble of the reflections]", 55, 0, 100, 1) * 0.01;
width = hslider("[13]Width[style:knob][unit:%][tooltip:Stereo width of the reflections]", 100, 0, 100, 1) * 0.01;
dens = hslider("[14]Density[style:knob][unit:%][tooltip:Separate reflections to an even blur]", 60, 0, 100, 1) * 0.01;
lc = fx.revlowK(21, 120);

s = fx.smoms(150, size); g = fx.smo(0.68 * dens); w = fx.smo(width);
// reflection times grow by about a third each, different on the two sides
gains = (0.55, 0.44, 0.35, 0.28, 0.23, 0.18, 0.144, 0.115);
// "Walls on the left": eight single echoes, very close together, and a little smeared.
el = fx.early(4000, 8, (149, 317, 563, 743, 1069, 1409, 1867, 2389), gains, s) : fx.apd(256, 83, g)
  : fx.apd(256, 197, g);
// "Walls on the right": eight others, so that both sides differ.
er = fx.early(4000, 8, (191, 283, 499, 829, 997, 1523, 1759, 2503), gains, s) : fx.apd(256, 97, g)
  : fx.apd(256, 181, g);
process = fx.insert(32, 0, (el, er : fx.stereowidth(w) : fx.cut2(lc, 2500.0 * pow(5.5, bright))));
