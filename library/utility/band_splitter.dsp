// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-841
declare name "Band Splitter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Sends the lows to one side and the highs to the other, for two chains side by side; the two add up to a flat response again.";
declare helix_class "utility";
declare helix_module "org.openhelix.utility.band_splitter";
declare tags "utility,split,crossover,biamp";

fx = library("fx_tone.lib");
// Crossover after S. H. Linkwitz, "Active crossover networks for noncoincident drivers", JAES
// 24(1), 1976 (two second-order sections per band).
freq = hslider("[11]Split[style:knob][unit:Hz][scale:log][tooltip:Border between lows and highs]", 300, 60, 4000, 1);
lowl = hslider("[12]Low[style:knob][unit:dB][tooltip:Level of the lows on the left]", 0, -40, 12, 0.1);
highl = hslider("[13]High[style:knob][unit:dB][tooltip:Level of the highs on the right]", 0, -40, 12, 0.1);
swap = checkbox("[14]Swap[tooltip:Lows to the right, highs to the left]");
join = checkbox("[15]Join[tooltip:Both bands on both sides, to hear the balance]");

// "Low part": keeps what is below the border, with a volume of its own.
lows = fx.lp2(freq) : fx.lp2(freq) : *(fx.smo(fx.db(lowl)));
// "High part": keeps what is above the border, with a volume of its own.
highs = fx.hp2(freq) : fx.hp2(freq) : *(fx.smo(fx.db(highl)));
// how much of the lows goes to each side; the highs get the rest
a = fx.smo(max(float(join), 1.0 - swap)); b = fx.smo(max(float(join), float(swap)));
// "Left or right": sends the low part to one side and the high part to the other, or both to both sides.
place(l, h) = l * a + h * b, l * b + h * a;
process = fx.mono <: lows, highs : place;
