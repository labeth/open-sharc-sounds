// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Seven Saws";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Seven detuned saws across the stereo picture: wide leads, chords and pads";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.sevensaws";
declare tags "trance,wide,poly";
declare nvoices "6";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Spread[style:knob][tooltip:Detuning of the outer saws]", 5, 0, 10, 0.1) / 10,
    hslider("[02]Mix[style:knob][tooltip:Level of the six outer saws]", 7, 0, 10, 0.1) / 10,
    hslider("[03]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Low-pass filter]", 6000, 100, 16000, 1),
    hslider("[04]Low Cut[style:knob][tooltip:Thins the sound under the note itself]", 5, 0, 10, 0.1) / 10,
    hslider("[05]Width[style:knob][tooltip:Stereo width of the saws]", 8, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(spread, mx, cut, low, width, a, d, s, r) = (side(1), side(0 - 1)) : par(i, 2, filter * (amp * 0.0663 * in.level))
with {
    f = in.pitch;
    c = 0.055 * spread * spread + 0.006 * spread;           // the widest saw: about a semitone
    outer = (0 - 1, 0 - 0.57, 0 - 0.18, 0.18, 0.56, 0.98) : par(i, 6, \(x).(in.saw_from(0.07 * (i + 1), f * (1 + c * x))));
    mid = in.saw(f);
    // Saws that begin together would add up to a crack at the first note, evenly spread ones would cancel its fundamental
    side(q) = mid * (1 - 0.5 * mx) + mx * 0.62 * (outer : par(i, 6, *(1 + q * width * w(i))) :> _);
    w(i) = select2(i % 2, 1, 0 - 1) * 0.8;
    fc = min(16000, cut * in.semi(in.vtone(24) + 6 * in.key + 12 * in.mod));
    filter = in.lp2(fc, 1.3) : in.hp1c(max(10, f * low));
    env = in.adsr(a, d, s, r, in.gate);
    amp = env * in.eased(env, in.vdb(18));
};
process = (tone, in.envelope(5, 1000, 8, 350)) : voice;
