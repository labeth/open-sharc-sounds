// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-818
declare name "Noise Gate";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Gate with hysteresis, hold and adjustable floor, keyed by a filtered copy of the signal";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.gate";
declare tags "gate,noise,utility";

gl = library("guitar.lib");

th = hslider("[01]Threshold[style:knob][unit:dB][tooltip:Opens above this level]", -55, -90, -10, 0.5);
rel = hslider("[02]Release[style:knob][unit:ms][scale:log][tooltip:Time to close]", 80, 5, 1000, 1);
floor0 = hslider("[03]Range[style:knob][unit:dB][tooltip:Gain while closed; small ranges only push the noise down]", -80, -90, -3, 1);
att = hslider("[04]Attack[style:knob][unit:ms][scale:log][tooltip:Time to open: long values fade notes in]", 0.5, 0.05, 50, 0.05);
hold = hslider("[05]Hold[style:knob][unit:ms][tooltip:Stays open at least this long]", 40, 0, 500, 1);
hyst = hslider("[06]Hysteresis[style:knob][unit:dB][tooltip:Closes this much below the threshold]", 6, 0, 20, 0.5);
kl = hslider("[07]Key Low Cut[style:knob][unit:Hz][scale:log][tooltip:Keeps mains hum out of the detector]", 90, 20, 500, 1);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
key(x) = x : gl.hp1(kl) : gl.lp1(6000) : abs : gl.ar(gl.tc(0.0002), gl.tc(0.012));
// Open flag with hysteresis, then a hold counter in samples.
flag(e) = loop ~ _ with { loop(o) = e > gl.db(th) * select2(o, 1, gl.db(0 - hyst)); };
held(o) = (loop ~ _) > 0 with { loop(c) = select2(o, max(0, c - 1), hold * 48 + 1); };
g(x) = gl.mix(gl.db(floor0), 1, x : key : flag : held : gl.ar(gl.tc(att * 0.0004), gl.tc(rel * 0.0004)));
process(x) = x * g(x) : show(x) with { show(x) = attach(_, gr(max(-30, gl.todb(g(x))))); };
