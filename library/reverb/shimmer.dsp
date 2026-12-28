// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Shimmer";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Part of every pass through a long hall is shifted, by one interval on the left lines and another on the right, so that the tail climbs or sinks into a choir.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.shimmer";
declare tags "reverb,shimmer,octave,harmony,ambient";

fx = library("fx_reverb.lib"); pit = library("fx_pitch.lib");
decay = fx.decayK(11, 5, 1.5, 16);
amount = hslider("[12]Shimmer[style:knob][unit:%][tooltip:Share of the tail that is shifted on each pass]", 45, 0, 100, 1) * 0.01;
ia = hslider("[13]Interval A[style:knob][unit:st][tooltip:Shift on the left lines, 0 for none]", 12, -12, 24, 1);
ib = hslider("[14]Interval B[style:knob][unit:st][tooltip:Shift on the right lines, 0 for none]", 12, -12, 24, 1);
damp = fx.dampK(21, 45); pre = fx.predelayK(22, 25);
lc = fx.revlowK(23, 160); hc = fx.revhighK(24, 6);
mod = hslider("[25]Mod[style:knob][unit:%][tooltip:Slow movement in the tail]", 45, 0, 100, 1) * 0.01;

// What comes out of the hall goes back in through the shifters. The hall itself keeps the unshifted
// sound, so it fades as Decay says; each generation is quieter than the last, and the limiter holds
// the loop where two opposite intervals pile up on one note. The highs die a little sooner
// than Damp says, for the octaves bring some of them back.
sh = fx.lag(0.38 * amount);
back(l, r) = rise(ia, l), rise(ib, r)
  with { lag = pit.splicelagn(1, 0, l + r);
    rise(st, x) = fx.soft(sh * float(st != 0) * pit.pshiftby(pit.dll, lag, fx.semis(st), fx.hp1(100, x))); };
hall = soften(349, 467), soften(367, 487)
  : fx.nest4(8100, (4027, 4621, 5237, 5953), (1103, 1289, 1429, 1613), (283, 331, 379, 431), decay - 0.2,
    fx.damp2hr(damp) * (1.0 - 0.3 * damp), 3500.0, fx.lag(mod * 26.0), 0.45, 0.55) : *(lv), *(lv);
soften(a, b) = fx.apd(512, a, 0.62) : fx.apd(512, b, 0.55);
lv = fx.lag(1.4 * fx.tailnorm(decay));
// "Room that climbs": what rings in the room goes in again with another pitch.
choir(x, y) = loop ~ (_, _) with { loop(l, r) = back(l, r) : +(x), +(y) : hall; };
process = fx.insert(34, 0, (fx.predelay(pre) : choir : fx.cut2(lc, hc)));
