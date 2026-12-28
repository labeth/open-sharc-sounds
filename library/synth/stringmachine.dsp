// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "String Machine";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Divided saws through a three-phase ensemble: the string keyboards of the seventies";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.stringmachine";
declare tags "strings,ensemble,vintage,poly";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Low Strings[style:knob][tooltip:Level of the lower octave]", 5, 0, 10, 0.1) / 10,
    hslider("[02]High Strings[style:knob][tooltip:Level of the upper octave]", 7, 0, 10, 0.1) / 10,
    hslider("[03]Brightness[style:knob][unit:Hz][scale:log][tooltip:Low-pass filter]", 4000, 500, 12000, 1),
    hslider("[04]Body[style:knob][tooltip:Resonance in the middle, as of a wooden box]", 4, 0, 10, 0.1) / 10,
    hslider("[05]Ensemble[style:knob][tooltip:Dry to full three-phase ensemble]", 9, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(low, high, bright, body, ens, a, d, s, r) =
    low * in.saw(f) + high * in.saw(2 * f) : in.hp1c(180) : in.lp1c(bright * in.semi(in.vtone(12) + 12 * in.mod))
    <: +(1.5 * body * in.bp2(700, 1.2)) : *(amp * 0.0869 * in.level) : in.place(0.5) : attach(_, ens), _
with {
    f = in.pitch;
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(9);
};
process = (tone, in.envelope(90, 5000, 9, 700)) : voice;
effect = in.strings3(wet) with { wet = tone : (!, !, !, !, _); };
