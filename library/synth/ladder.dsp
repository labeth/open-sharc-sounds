// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873, REQ-SND-927
declare name "Ladder Mono";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Three oscillators into a four-pole ladder filter with drive and glide: fat basses and leads";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.ladder";
declare tags "analogue,mono,bass,lead";
declare nvoices "1";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Filter frequency at middle C]", 500, 40, 12000, 1),
    hslider("[02]Resonance[style:knob][tooltip:Emphasis up to the edge of whistling]", 3, 0, 10, 0.1) / 10,
    hslider("[03]Filter Env[style:knob][unit:semitones][tooltip:How far the envelope opens the filter]", 32, 0, 72, 1),
    hslider("[04]Drive[style:knob][tooltip:Level into the filter, which overloads softly]", 4, 0, 10, 0.1) / 10,
    hslider("[05]Glide[style:knob][unit:ms][scale:log][tooltip:Time to slide between notes]", 30, 1, 2000, 1) / 1000));
osc = hgroup("[02]Oscillators", (
    nentry("[01]Wave[style:menu{'Saw':0;'Pulse':1}][tooltip:Shape of oscillators 1 and 2]", 0, 0, 1, 1),
    nentry("[02]Range 2[style:knob][unit:semitones][tooltip:Oscillator 2 against oscillator 1]", 0, -24, 24, 1),
    nentry("[03]Range 3[style:knob][unit:semitones][tooltip:Oscillator 3 (triangle) against oscillator 1]", -12, -24, 24, 1),
    hslider("[04]Osc 2[style:knob][tooltip:Level of oscillator 2]", 8, 0, 10, 0.1) / 10,
    hslider("[05]Osc 3[style:knob][tooltip:Level of oscillator 3]", 6, 0, 10, 0.1) / 10,
    hslider("[06]Detune[style:knob][unit:cent][tooltip:Oscillator 2 against oscillator 1]", 6, 0, 50, 0.1)));
filt = hgroup("[03]Filter", (
    hslider("[01]F Decay[style:knob][unit:ms][scale:log][tooltip:Time for the filter to close]", 500, 10, 10000, 1) / 1000,
    hslider("[02]F Sustain[style:knob][tooltip:Filter opening while the key is held]", 2, 0, 10, 0.1) / 10,
    hslider("[03]Key Track[style:knob][unit:%][tooltip:How far the filter follows the keys]", 60, 0, 100, 1) / 100));
legato = checkbox("legato");

// "One key": makes the whole tone; only one key sounds at a time.
voice(cut, res, fenv, drv, gl, w, i2, i3, l2, l3, det, fd, fs, track, a, d, s, r) =
    (in.vco(w, 0.35, f) + l2 * in.vco(w, 0.5, f * in.semi(i2 + det / 100)) + l3 * 1.6 * in.tri(f * in.semi(i3)))
    : *(gin) : in.ladder(fc, res * 1.05) : *(amp * comp * in.level) : in.dcblock : in.joined <: _, _
with {
    f = in.pitchg(gl);
    gin = 0.2 * in.db(24 * drv);
    comp = 0.385 * in.db(0 - 15 * drv) * (1 + res);
    fe = in.adsr(a, fd, fs, r, in.gate);
    fc = min(15000, cut * in.semi(12 * track * in.key + fe * fenv + in.vtone(30) + 24 * in.mod));
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(15);
};
process = (tone, osc, filt, in.envelope(2, 1200, 8, 150)) : voice : attach(_, legato), _;
