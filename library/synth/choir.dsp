// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872
// Formant centres of the vowels: G. Peterson, H. Barney, JASA 24(2), 1952, rounded. The air in the voice
// lies between the harmonics by design.
declare name "Vocal Choir";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Voices from three moving formants, from ah to ee: choirs and singing pads";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.choir";
declare tags "choir,vocal,pad,poly";
declare nvoices "6";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Vowel[style:knob][tooltip:oo - oh - ah - eh - ee]", 5, 0, 10, 0.01) / 2.5,
    hslider("[02]Motion[style:knob][tooltip:Slow change of the vowel]", 2, 0, 10, 0.1) / 10,
    hslider("[03]Size[style:knob][unit:semitones][tooltip:Deep to bright voices]", 0, -7, 7, 0.1),
    hslider("[04]Breath[style:knob][tooltip:Air in the voice]", 3, 0, 10, 0.1) / 10,
    hslider("[05]Ensemble[style:knob][tooltip:One singer to a choir]", 7, 0, 10, 0.1) / 10));

singers = hgroup("[02]Singers",
    hslider("[01]Vibrato[style:knob][unit:cent][tooltip:Vibrato that comes in while a note is held]", 14, 0, 60, 1));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(vowel, motion, size, breath, ens, vib, a, d, s, r) =
    (in.formant(f, f1, p, w) + g2 * in.formant(f, f2, p, w * w) + g3 * in.formant(f, f3, p, w * w) + breath * air * w)
    * (amp * 0.108 * in.level) : in.dcblock : in.joined : in.place(0.7) : attach(_, ens), _
with {
    late = in.adsr(0.9, 1, 1, 0.2, in.gate);
    f = in.pitch * in.held(in.cent(vib * late * in.lfo(5.1 + 0.6 * in.frac(in.key * 2.3))));
    v = in.held(in.clamp(0, 4, vowel + motion * 1.5 * in.lfo(0.21) + in.mod * 2 + 0.6 * (in.gain - 0.7)));
    k = in.semi(size);
    at(l) = in.held(in.mix(in.pick(5, int(v), l), in.pick(5, min(4, int(v) + 1), l), v - int(v)));
    f1 = max(f, k * at((300, 450, 750, 550, 290)));
    f2 = k * at((700, 850, 1200, 1800, 2300));
    f3 = k * at((2300, 2500, 2700, 2600, 3000));
    g2 = at((0.35, 0.5, 0.6, 0.45, 0.35)) * (0.4 + 0.9 * in.gain);
    g3 = at((0.08, 0.12, 0.25, 0.3, 0.35)) * (0.1 + 1.2 * in.gain);
    p = in.phase(in.held(f / in.FS));
    w = 0.5 + 0.5 * in.cosc(p);
    air = 0.9 * in.bp2(f2, 0.4, in.noise);
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(14);
};
process = (tone, singers, in.envelope(140, 4000, 9, 500)) : voice;
effect = in.ensemble(0.7, 1.6, wet) with { wet = tone : (!, !, !, !, _); };
