// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872
// Breath noise lies between the harmonics by design.
declare name "Breath Pipe";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A blown pipe: air, a soft tone and a chiff at the start";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.breathpipe";
declare tags "flute,wind,poly";
declare nvoices "6";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Air[style:knob][tooltip:Noise of the breath]", 4, 0, 10, 0.1) / 10,
    hslider("[02]Overtones[style:knob][tooltip:Pure flute to reedy pipe]", 4, 0, 10, 0.1) / 10,
    hslider("[03]Chiff[style:knob][tooltip:Burst at the start of a note]", 5, 0, 10, 0.1) / 10,
    hslider("[04]Vibrato[style:knob][tooltip:Vibrato that comes in while a note is held]", 4, 0, 10, 0.1) / 10,
    hslider("[05]Stopped[style:knob][tooltip:Open pipe to stopped pipe, which has odd overtones only]", 2, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(air, over, chiff, vib, stop, a, d, s, r) =
    (pipe * (1 + 0.25 * trem) + wind) * (amp * 0.0869 * in.level) : in.joined : in.place(0.6)
with {
    late = in.adsr(0.9, 1, 1, 0.1, in.gate);
    trem = vib * late * in.lfo(4.9);
    chf = in.fall(0.09, 0.05, in.gate) * chiff;
    f = in.pitch * (1 + 0.004 * trem);
    p = in.phase(in.held(f / in.FS));
    h(n, g) = g * in.cosc(in.frac(n * p)) * in.held(min(1, max(0, 19000 / f - n)));
    o = over * (0.1 + 1.3 * in.gain) * (1 + 0.3 * trem) + 0.5 * in.mod;
    pipe = h(1, 1) + h(2, 0.5 * o * (1 - stop) + chf) + h(3, 0.35 * o + 0.6 * chf) + h(4, 0.16 * o * (1 - stop)) + h(5, 0.12 * o);
    blow = air * (0.4 + 0.9 * in.gain);
    wind = in.bp2(min(9000, 2 * f), 0.25, in.noise) * (blow + 3 * chf) + 0.08 * blow * in.noise;
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(16);
};
process = (tone, in.envelope(45, 3000, 9, 150)) : voice;
