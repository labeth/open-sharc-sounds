// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Phase Bend";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Cosines read at an uneven speed: hollow, nasal and resonant digital tones";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.phasebend";
declare tags "phase distortion,digital,poly";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Bend[style:knob][tooltip:Distortion of the phase: from a sine to a bright wave]", 8, 0, 10, 0.1) / 10,
    nentry("[02]Shape[style:menu{'Saw':0;'Square':1;'Resonant':2}][tooltip:How the phase is bent]", 0, 0, 2, 1),
    hslider("[03]Bend Decay[style:knob][unit:ms][scale:log][tooltip:Time for the bend to fade]", 1200, 10, 10000, 1) / 1000,
    hslider("[04]Bend Hold[style:knob][tooltip:Bend left while the key is held]", 2, 0, 10, 0.1) / 10,
    hslider("[05]Detune[style:knob][unit:cent][tooltip:A second voice line against the first]", 8, 0, 50, 0.1)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(bend, shape, bd, bh, det, a, d, s, r) = (line(1) + line(in.cent(det))) * (amp * 0.0888 * in.level) : in.dcblock : in.joined : in.place(0.6)
with {
    f = in.pitch;
    be = in.adsr(a, bd, bh, r, in.gate) * bend * in.clamp(0, 1, 0.25 + in.gain + 0.4 * in.mod);
    line(k) = select2(shape == 2, first, window * in.mix(first, in.cosc(in.frac((n + 1) * p)), h - n)) with {
        p = in.phase(in.held(f * k / in.FS));
        // The short leg of the phase: never under six samples, or the bend would alias
        knee = in.held(max(min(0.5, 6 * f * k / in.FS), 0.5 - 0.49 * be));
        saw = select2(p < knee, 0.5 + 0.5 * (p - knee) * in.held(1 / (1 - knee)), 0.5 * p * in.held(1 / knee));
        square = 0.5 * (min(1, in.frac(2 * p) * in.held(0.5 / knee)) + (p >= 0.5));
        h = in.harmonic(f * k, min(10000, f * k * in.semi(48 * be)), p);
        n = floor(h);
        first = in.cosc(select3(shape, saw, square, in.frac(n * p)));
        window = (1 - p) * min(1, p * in.held(min(16, in.FS / (8 * f * k))));
    };
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(18);
};
process = (tone, in.envelope(3, 2500, 5, 300)) : voice;
