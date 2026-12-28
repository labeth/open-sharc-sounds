// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-818
declare name "Noise Fade";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Noise reducer without a hard edge: a treble filter that follows the note and a gentle expander";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.noisefade";
declare tags "noise,expander,transparent";

gl = library("guitar.lib");

th = hslider("[01]Threshold[style:knob][unit:dB][tooltip:Level under which reduction begins]", -58, -85, -25, 0.5);
amt = hslider("[02]Reduction[style:knob][tooltip:Expansion ratio below the threshold]", 6, 0, 10, 0.1) / 10;
filt = hslider("[03]Filter[style:knob][tooltip:How far the treble closes as the note fades]", 6, 0, 10, 0.1) / 10;
rel = hslider("[04]Release[style:knob][unit:ms][scale:log][tooltip:Follows the decay of the strings]", 180, 20, 1000, 1);
level = gl.levelKnob(5);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
lev(x) = x : gl.hp1(70) : abs : gl.ar(gl.tc(0.0004), gl.tc(rel * 0.001)) : gl.todb;
under(x) = max(0, th + 6 - lev(x)); // dB below the threshold
// A one-pole low-pass whose coefficient falls with the level; hiss sits above the last harmonics.
slide(x) = loop ~ _ with { c = 1 / (1 + under(x) * filt * 0.6); loop(y) = y + (0.05 + 0.95 * c) * (x - y); };
process(x) = slide(x) * gl.db(gr(0 - min(60, under(x) * 2.2 * amt)) + level);
