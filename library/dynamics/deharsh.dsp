// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "De-Harsh";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Ducks one adjustable band only while it is too loud: pick scrape, fizz, sibilance";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.deharsh";
declare tags "de-esser,dynamic eq,fizz";
declare helix_test "level=-30:-20";

gl = library("guitar.lib");

f = hslider("[01]Frequency[style:knob][unit:Hz][scale:log][tooltip:Centre of the watched band]", 3500, 1000, 10000, 10);
amt = hslider("[02]Amount[style:knob][tooltip:Strongest cut: up to 18 dB]", 6, 0, 10, 0.1) / 10;
sens = hslider("[03]Sensitivity[style:knob][tooltip:How prominent the band must be against the whole sound]", 5, 0, 10, 0.1) / 10;
q = hslider("[04]Width[style:knob][unit:Q][scale:log][tooltip:Higher is narrower]", 1.2, 0.5, 4, 0.1);
rel = hslider("[05]Release[style:knob][unit:ms][scale:log][tooltip:Recovery]", 60, 10, 400, 1);
listen = checkbox("[06]Listen[tooltip:Hear the watched band alone]");
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
// Relative detector: the band against the full signal, so it works at any playing level.
b(x) = gl.bpq(f, q, x);
e(t, x) = abs(x) : gl.ar(gl.tc(t), gl.tc(rel * 0.001));
over(x) = e(0.001, b(x)) / (e(0.002, x) + 0.0005) * (1 + 9 * sens * sens);
cut(x) = 1 - (1 - gl.db(-18 * amt)) * o * o / (o * o + 0.6) with { o = max(0, over(x) - 0.25); };
shown(g) = attach(g, gr(gl.meter(g)));
process(x) = select2(listen, x - b(x) * (1 - k), b(x)) with { k = shown(cut(x)); };
