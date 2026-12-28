// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-873
// Keys are hardly velocity-sensitive, as on the instruments of the time.
declare name "Combo Organ";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Transistor organ of the beat years: thin, bright tabs and vibrato";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.combo";
declare tags "organ,poly,vintage";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Flute 8[style:knob][tooltip:Soft tab at the pitch of the keys]", 6, 0, 10, 0.1) / 10,
    hslider("[02]Reed 8[style:knob][tooltip:Bright tab at the pitch of the keys]", 5, 0, 10, 0.1) / 10,
    hslider("[03]Reed 4[style:knob][tooltip:Bright tab one octave higher]", 5, 0, 10, 0.1) / 10,
    hslider("[04]Bass 16[style:knob][tooltip:Tab one octave lower]", 2, 0, 10, 0.1) / 10,
    hslider("[05]Vibrato[style:knob][unit:cent][tooltip:Depth of the vibrato]", 14, 0, 60, 1)));
more = hgroup("[02]More", (
    hslider("[01]Vib Rate[style:knob][unit:Hz][tooltip:Speed of the vibrato]", 6.4, 2, 10, 0.1),
    hslider("[02]Release[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 30, 10, 3000, 1) / 1000));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(flute, reed8, reed4, bass, vib, rate, r) =
    (flute * 1.6 * in.tri(f) + reed + bass * 1.6 * in.lp1c(700, in.vco(1, 0.5, 0.5 * f)))
    * (0.0506 * in.adsr(0.002, 1, 1, r, in.gate) * in.vdb(4) * in.level) : in.place(0.2)
with {
    f = in.pitch * in.held(in.cent(vib * in.lfo(rate)));
    reed = reed8 * in.vco(1, 0.27, f) + 0.8 * reed4 * in.vco(1, 0.5, 2 * f) : in.hp1c(450) : in.lp1c(6500);
};
process = (tone, more) : voice;
