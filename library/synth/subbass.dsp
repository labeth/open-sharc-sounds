// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Sub Bass";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A deep sine with adjustable warmth and a short click: bass that is felt";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.subbass";
declare tags "bass,mono,sub";
declare nvoices "1";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Warmth[style:knob][tooltip:Overtones from soft overload]", 3, 0, 10, 0.1) / 10,
    hslider("[02]Punch[style:knob][unit:semitones][tooltip:Pitch drop at the start of a note]", 7, 0, 36, 1),
    hslider("[03]Click[style:knob][tooltip:Short attack noise that small speakers can play]", 2, 0, 10, 0.1) / 10,
    hslider("[04]Glide[style:knob][unit:ms][scale:log][tooltip:Time to slide between notes]", 20, 1, 2000, 1) / 1000,
    hslider("[05]Octave Up[style:knob][tooltip:A quiet sine one octave higher]", 0, 0, 10, 0.1) / 10));
legato = checkbox("legato");

// "One key": makes the whole tone; only one key sounds at a time.
voice(warm, punch, click, gl, up, a, d, s, r) =
    (in.osc(f) + 0.5 * up * in.osc(2 * f)) * (0.35 + drv) : in.sat : *(out)
    : *(amp) : +(in.lp1c(2500, in.noise) * in.decay(0.012, in.strike * in.sq(in.gain)) * click * 0.312 * in.level) : in.dcblock : in.joined <: _, _
with {
    drop = in.adsr(0.001, 0.06, 0, 0.05, in.gate);
    f = in.pitchg(gl) * in.held(in.semi(punch * drop));
    drv = 5 * in.sq(warm) * (0.15 + in.sq(in.gain)) + 2 * in.mod;
    out = 0.131 / in.sat(0.35 + drv);
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(14) * in.level;
};
process = (tone, in.envelope(2, 1500, 9, 90)) : voice : attach(_, legato), _;
