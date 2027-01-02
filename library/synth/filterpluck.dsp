// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Filter Pluck";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Short filtered saws and squares with a snap: sequences and arpeggios";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.filterpluck";
declare tags "pluck,poly,sequence";
// The square lies an octave under the key and the saws beat, which misleads a single pitch figure;
// test_instruments.py measures the tuning
declare helix_test "nopitch";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Filter frequency at rest]", 300, 40, 8000, 1),
    hslider("[02]Snap[style:knob][unit:semitones][tooltip:How far each note opens the filter]", 44, 0, 72, 1),
    hslider("[03]Decay[style:knob][unit:ms][scale:log][tooltip:Length of a note at middle C]", 720, 50, 8000, 1) / 1000,
    hslider("[04]Resonance[style:knob][tooltip:Emphasis at the filter frequency]", 4, 0, 10, 0.1) / 10,
    hslider("[05]Square[style:knob][tooltip:Saw to a square one octave lower]", 3, 0, 10, 0.1) / 10));
more = hgroup("[02]More", (
    hslider("[01]Release[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 250, 10, 5000, 1) / 1000,
    hslider("[02]Detune[style:knob][unit:cent][tooltip:Second oscillator against the first]", 6, 0, 40, 0.1)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(cut, snap, d, res, sqr, r, det) =
    in.saw(f) * (1 - sqr) + in.vco(1, 0.5, 0.5 * f * in.cent(det)) * sqr + 0.5 * in.saw(f * in.cent(0 - det))
    : in.lp2(fc, 2 - 1.85 * res) : *(amp * 0.82) : in.sat : *(0.38 * in.level) : in.dcblock : in.place(0.8)
with {
    f = in.pitch;
    t = d * in.semi(0 - 2 * in.key);
    fe = in.sq(in.fall(t * 0.625, r, in.gate));
    fc = min(16000, cut * in.semi(7 * in.key + fe * snap + in.vtone(30) + 24 * in.mod));
    // Not faster: on a voice that another note leaves, the filter is full and a soft note would begin with a snap. For the
    // same reason the level turns no corner at a stroke, if the voice still sounds
    amp = in.adsr(0.0015, t, 0, r, in.gate) * in.vdb(16) <: in.slew(0.0003), _ : \(soft, x).(select2(full(x), x, soft));
    full(x) = in.hold(in.strike, x' > 0.0001);
};
process = (tone, more) : voice;
