// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Sync Lead";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A saw forced back to the start by a lower one: tearing, vocal leads";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.synclead";
declare tags "lead,mono,sync";
declare nvoices "1";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Height[style:knob][unit:semitones][tooltip:Height of the forced saw above the note]", 19, 0, 48, 0.1),
    hslider("[02]Sync Env[style:knob][unit:semitones][tooltip:How far the envelope raises it]", 18, -24, 36, 1),
    hslider("[03]Sweep[style:knob][unit:ms][scale:log][tooltip:Time of the envelope]", 700, 10, 8000, 1) / 1000,
    hslider("[04]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Low-pass filter]", 5000, 300, 16000, 1),
    hslider("[05]Glide[style:knob][unit:ms][scale:log][tooltip:Time to slide between notes]", 40, 1, 2000, 1) / 1000));
legato = checkbox("legato");

// "One key": makes the whole tone; only one key sounds at a time.
voice(sync, depth, sweep, cut, gl, a, d, s, r) =
    in.syncp(in.phase_at(dt * in.ahead, dt), in.held(1 / f1), ratio) + 0.4 * in.saw(f * 0.5) : in.lp2(fc, 1.2) : in.dcblock
    : *(amp * 0.104 * in.level) : in.joined <: _, _
with {
    f = in.pitchg(gl);
    f1 = f / in.FS;
    dt = in.held(f1);
    e = in.adsr(0.002, sweep, 0, r, in.gate);
    ratio = in.ramp(in.held(min(9000 / f, in.semi(max(0, sync + depth * e * (0.4 + 0.75 * in.gain) + 12 * in.mod)))));
    fc = min(16000, cut * in.semi(in.vtone(24)));
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(14);
};
process = (tone, in.envelope(3, 1500, 9, 200)) : voice : attach(_, legato), _;
