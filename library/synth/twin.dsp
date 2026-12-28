// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873, REQ-SND-927
declare name "Twin Analogue";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two oscillators with a sub, a resonant filter and two envelopes: the everyday polyphonic synthesiser";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.twin";
declare tags "analogue,poly,subtractive";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Filter frequency at middle C]", 900, 40, 12000, 1),
    hslider("[02]Resonance[style:knob][tooltip:Emphasis at the filter frequency]", 2.5, 0, 10, 0.1) / 10,
    hslider("[03]Filter Env[style:knob][unit:semitones][tooltip:How far the envelope opens the filter]", 30, 0, 72, 1),
    hslider("[04]Mix[style:knob][tooltip:Oscillator 1 to oscillator 2]", 5, 0, 10, 0.1) / 10,
    hslider("[05]Detune[style:knob][unit:cent][tooltip:Oscillator 2 against oscillator 1]", 7, 0, 50, 0.1)));
osc = hgroup("[02]Oscillators", (
    nentry("[01]Wave 1[style:menu{'Saw':0;'Pulse':1}][tooltip:Shape of oscillator 1]", 0, 0, 1, 1),
    nentry("[02]Wave 2[style:menu{'Saw':0;'Pulse':1}][tooltip:Shape of oscillator 2]", 0, 0, 1, 1),
    hslider("[03]Width[style:knob][unit:%][tooltip:Pulse width of both oscillators]", 50, 5, 50, 1) / 100,
    nentry("[04]Interval[style:knob][unit:semitones][tooltip:Oscillator 2 above oscillator 1]", 0, -24, 24, 1),
    hslider("[05]Sub[style:knob][tooltip:Sine one octave down]", 2, 0, 10, 0.1) / 10,
    hslider("[06]Key Track[style:knob][unit:%][tooltip:How far the filter follows the keys]", 50, 0, 100, 1) / 100));
filt = hgroup("[03]Filter", (
    hslider("[01]F Decay[style:knob][unit:ms][scale:log][tooltip:Time for the filter to close]", 700, 10, 10000, 1) / 1000,
    hslider("[02]F Sustain[style:knob][tooltip:Filter opening while the key is held]", 2, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(cut, res, fenv, mx, det, w1, w2, width, itv, sub, track, fd, fs, a, d, s, r) =
    tones : filter : loudness : sides
with {
    // "Two tones and a deep one": two bright tones, by default close together, which makes them full, and a
    // round one an octave below.
    tones = o1 * (1 - mx) + o2 * mx + sub * in.osc(f * 0.5);
    // "Filter that moves": holds the top back, opens as far as its knob says when the key goes down, and
    // closes again as the note goes on.
    filter = in.lp2(fc, 2 - 1.9 * res);
    // "Rise and fall": lets the tone through while the key is down, louder for a hard key, and lets it fade
    // when it is released. The knob Level is in it, too.
    loudness = *(amp * 0.245 * in.level) : in.dcblock : in.joined;
    // "Left or right by the key": puts low keys more to the left and high keys more to the right.
    sides = in.place(0.6);
    f = in.pitch;
    // "First tone": bright or hollow, as the knob Wave 1 says.
    o1 = in.vco(w1, width, f);
    // "Second tone": the same, moved up or down by the knobs Interval and Detune.
    o2 = in.vco(w2, width, f * in.semi(itv + det / 100));
    fe = in.adsr(a, fd, fs, r, in.gate);
    fc = min(16000, cut * in.semi(12 * track * in.key + fe * fenv + in.vtone(30) + 24 * in.mod));
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(23);
};
process = (tone, osc, filt, in.envelope(3, 900, 6, 350)) : voice;
