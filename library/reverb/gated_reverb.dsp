// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Gated Reverb";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A big dense tail that stands still and is then cut off: opened by each attack, held, closed.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.gated_reverb";
declare tags "reverb,gated,drums,eighties";

fx = library("fx_reverb.lib");
hold = hslider("[11]Open Time[style:knob][unit:ms][tooltip:How long the gate stays open]", 260, 40, 1000, 1);
rel = hslider("[12]Release[style:knob][unit:ms][scale:log][tooltip:How fast it closes]", 30, 5, 500, 1);
sens = hslider("[13]Threshold[style:knob][unit:dB][tooltip:Input level that opens the gate]", -42, -60, 0, 0.5);
size = fx.sizeK(14, 70);
damp = fx.dampK(21, 20); pre = fx.predelayK(22, 0);
lc = fx.revlowK(23, 120); hc = fx.revhighK(24, 11);

gate(x) = loop ~ _ : >(0.0) : float
with { on = fx.env(0.5, 8, x) > fx.db(sens);
  loop(c) = select2(on, max(0.0, c - 1.0), fx.ms2s(hold)); };
// While the gate is open the tail hardly fades; closed, it empties, so that the next note starts clean.
lens = (599, 701, 821, 967, 1129, 1319, 1543, 1801);
net(o) = fx.fdnf(3200, lens, size, 9, fx.damp2hr(damp), 4500, 3, 0.9, par(i, 8, *(0.7 + 0.3 * o)));
// "Room that closes": a dense room that is cut off a moment after each note.
wet(x, y) = x, y : fx.diff4(0, 0.7), fx.diff4(1, 0.7) : fx.split8 : net(fx.glide(2, 30, open)) : fx.join8
  : *(g), *(g) : fx.cut2(lc, hc)
  with { open = gate(max(abs(x), abs(y))); g = 0.28 * fx.glide(2, rel, open); };
process = fx.insert(30, -6.0, (fx.predelay(pre) : wet));
