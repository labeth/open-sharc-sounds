// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Brass Poly";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Saws whose filter opens like a player's breath: stabs, swells and fanfares";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.brass";
declare tags "brass,poly";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Breath[style:knob][unit:semitones][tooltip:How far the filter opens]", 40, 10, 72, 1),
    hslider("[02]Swell[style:knob][unit:ms][scale:log][tooltip:Time for the filter to open]", 60, 5, 2000, 1) / 1000,
    hslider("[03]Edge[style:knob][tooltip:Resonance of the filter]", 2, 0, 10, 0.1) / 10,
    hslider("[04]Detune[style:knob][unit:cent][tooltip:The second player against the first]", 8, 0, 40, 0.1),
    hslider("[05]Vibrato[style:knob][unit:cent][tooltip:Vibrato that comes in while a note is held]", 6, 0, 50, 1)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(breath, swell, edge, det, vib, a, d, s, r) =
    in.saw(f) + in.saw(f * in.cent(det)) : in.lp2(fc, 2 - 1.7 * edge) : in.hp1c(60) : *(amp * 0.0928 * in.level) : in.joined : in.place(0.6)
with {
    late = in.adsr(1.2, 1, 1, 0.1, in.gate);
    slip = 0 - 40 * in.adsr(0.0005, 0.12, 0, 0.1, in.gate) * in.gain;       // the lip finds the note
    f = in.pitch * in.held(in.cent(vib * late * in.lfo(5.2) + slip));
    open = in.adsr(swell, 1.2, 0.65, r, in.gate);
    fc = min(14000, 220 * in.semi(6 * in.key + open * breath + in.vtone(26) + 12 * in.mod));
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(16);
};
process = (tone, in.envelope(25, 1500, 8, 200)) : voice;
