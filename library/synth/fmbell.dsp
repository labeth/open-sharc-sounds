// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-929
// The partials beside the note are inharmonic by design.
declare name "FM Bell";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two inharmonic sine pairs with long decays: bells, gongs and glass";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.fmbell";
declare tags "fm,bell,poly";
// A bell has no harmonic series, and a large one rings on after the key
declare helix_test "nopitch,release=-24";
declare nvoices "12";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Metal[style:knob][tooltip:Strength of the inharmonic overtones]", 5, 0, 10, 0.1) / 10,
    hslider("[02]Ratio[style:knob][tooltip:Which overtones: near 1.4 gongs, 3.5 bells, 7 glass]", 3.5, 1, 9, 0.01),
    hslider("[03]Ring[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 5, 0.3, 15, 0.1),
    hslider("[04]Damp[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 1500, 20, 8000, 1) / 1000,
    hslider("[05]Beat[style:knob][unit:Hz][tooltip:Slow beating between the two pairs]", 0.7, 0, 6, 0.1)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(metal, ratio, ring, damp, beat) =
    (in.op(f, 1, m1) * a1 + in.op(f + beat, 1, m2) * a2 * 0.4) * (0.146 * in.vdb(24) * in.level) : in.joined : in.place(0.8)
with {
    f = in.pitch;
    t = ring * in.semi(0 - 5 * in.key);
    a1 = in.fall(t, damp, in.gate);
    a2 = in.fall(t * 0.45, damp, in.gate);
    hit = metal * (0.25 + in.sq(in.gain)) + 0.3 * in.mod;
    m1 = in.op(f, ratio, 0) * a2 * in.index(f, ratio, 0.6 * hit);
    m2 = in.op(f, ratio * 1.41, 0) * in.sq(a2) * in.index(f, ratio * 1.41, 0.5 * hit);
};
process = tone : voice;
