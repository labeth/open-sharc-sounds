// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Tiled Room";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Hard bright walls close together: flutter between two of them and a sharp, glassy tail.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.tiled_room";
declare tags "reverb,bright,small";

fx = library("fx_reverb.lib");
decay = fx.decayK(11, 1.1, 0.2, 4); size = fx.sizeK(12, 60);
flut = hslider("[13]Flutter[style:knob][unit:%][tooltip:Echo rattling between two walls]", 35, 0, 100, 1) * 0.01;
damp = fx.dampK(14, 12);
pre = fx.predelayK(21, 0); lc = fx.revlowK(22, 180); hc = fx.revhighK(23, 14);

s = fx.smoms(250, size); f = fx.smo(2.0 * flut);
// "Flutter between two walls": one short echo that goes to and fro.
// a bare comb between two parallel walls; its colour is the rattle
// that outlasts the first half of the tail
flutter(d) = fx.echo(fx.dls(2400, d * s), fx.colour(9000, 300), fx.smo(fx.g60(d * size, 0.8 * decay))) : *(f);
// "Tail of the room": eight very short delays that feed one another until they are too quiet to hear.
tail = fx.tank8(1600, (211, 257, 311, 379, 461, 557, 673, 811), size, decay, fx.damp2hr(damp), 6000,
  0, 1.3, 0.5, 0.65);
// "Two ears": both sides hear nearly the same of the low part.
// Two ears hear nearly the same of waves much longer than a head, and so small a room has few
// resonances there: low ones must not stand against each other on the sides.
ears(l, r) = m + d, m - d with { m = 0.5 * (l + r); d = 0.5 * (l - r) : fx.hp1(500); };
process = fx.insert(26, 0,
  (fx.predelay(pre) <: tail, flutter(887), flutter(941) :> ears : fx.cut2(lc, hc)));
