// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873, REQ-SND-928
declare name "Acid Line";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "One oscillator into a resonant ladder with accent and slide: squelching sequencer lines";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.acid";
declare tags "bass,mono,acid,sequence";
declare nvoices "1";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Filter frequency with the envelope closed]", 260, 40, 5000, 1),
    hslider("[02]Resonance[style:knob][tooltip:Squelch]", 8, 0, 10, 0.1) / 10,
    hslider("[03]Env Depth[style:knob][unit:semitones][tooltip:How far each note opens the filter]", 32, 0, 60, 1),
    hslider("[04]Decay[style:knob][unit:ms][scale:log][tooltip:Time for the filter to close]", 350, 30, 3000, 1) / 1000,
    hslider("[05]Accent[style:knob][tooltip:How much louder, brighter and shorter hard notes are]", 7, 0, 10, 0.1) / 10));
more = hgroup("[02]More", (
    nentry("[01]Wave[style:menu{'Saw':0;'Square':1}][tooltip:Oscillator shape]", 0, 0, 1, 1),
    hslider("[02]Slide[style:knob][unit:ms][scale:log][tooltip:Time to slide between tied notes]", 60, 1, 1000, 1) / 1000,
    hslider("[03]Drive[style:knob][tooltip:Overload after the filter]", 3, 0, 10, 0.1) / 10,
    hslider("[04]Release[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 40, 5, 2000, 1) / 1000));
legato = nentry("legato[style:menu{'Off':0;'On':1}]", 1, 0, 1, 1);         // without it no note is tied

// "One key": makes the whole tone; only one key sounds at a time.
voice(cut, res, depth, d, acc, w, gl, drv, r) =
    in.vco(w, 0.5, f) * 0.35 : in.ladder(fc, res * 1.02) : *(amp * push) : in.sat : *(out) : in.dcblock : in.joined <: _, _
with {
    f = in.pitchtied(gl);
    hard = acc * max(0, in.gain - 0.6) * 2.5;               // velocities over 0.6 are accents
    fe = in.adsr(0.003, d * (1 - 0.4 * hard), 0, d, in.gate);
    fc = min(12000, cut * in.semi(fe * (depth + 24 * hard) + in.vtone(16) + 24 * in.mod));
    amp = in.adsr(0.002, 4, 0.5, r, in.gate) * in.vdb(12 + 8 * acc);
    push = (1 + res) * (1 + 6 * drive);
    out = 0.217 * in.level / (1 + 1.6 * drive);
    drive = in.slew(0.005, drv);
};
process = (tone, more) : voice : attach(_, legato), _;
