// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Warm Pad";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Slow saws through a gentle filter and an ensemble: a bed under a song";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.warmpad";
declare tags "pad,poly,ensemble";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Low-pass filter at middle C]", 900, 100, 8000, 1),
    hslider("[02]Motion[style:knob][tooltip:Slow movement of the filter, different for each voice]", 4, 0, 10, 0.1) / 10,
    hslider("[03]Detune[style:knob][unit:cent][tooltip:The second saw against the first]", 9, 0, 40, 0.1),
    hslider("[04]Octave[style:knob][tooltip:Level of a saw one octave lower]", 4, 0, 10, 0.1) / 10,
    hslider("[05]Ensemble[style:knob][tooltip:Slow stereo chorus after the voices]", 6, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(cut, motion, det, oct, ens, a, d, s, r) =
    in.saw(f) + in.saw(f * in.cent(det)) + oct * in.saw(0.5 * f) : in.lp2(fc, 1.4) : in.lp1c(fc * 2)
    : *(amp * 0.0794 * in.level) : in.dcblock : in.joined : in.place(0.9) : attach(_, ens), _
with {
    f = in.pitch;
    fc = min(12000, cut * in.semi(8 * in.key + 9 * motion * in.lfo(0.13 + 0.07 * in.frac(in.key * 3.7)) + in.vtone(20) + 24 * in.mod));
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(14);
};
process = (tone, in.envelope(450, 4000, 8, 1500)) : voice;
effect = in.ensemble(0.45, 1.8, wet) with { wet = tone : (!, !, !, !, _); };
