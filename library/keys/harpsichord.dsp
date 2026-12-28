// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-873, REQ-SND-926, REQ-SND-929
// A quill plucks with the same force at any key speed, so velocity changes little.
declare name "Plucked Keys";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two choirs of plucked wire, an octave apart, with the small noise of the key going back";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.harpsichord";
declare tags "harpsichord,baroque,poly,string";
declare nvoices "6";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Eight Foot[style:knob][tooltip:Level of the strings at the pitch of the keys]", 8, 0, 10, 0.1) / 10,
    hslider("[02]Four Foot[style:knob][tooltip:Level of the strings one octave higher]", 5, 0, 10, 0.1) / 10,
    hslider("[03]Pluck[style:knob][tooltip:Place of the plectrum: thin at the nut, round further in]", 4, 0.5, 10, 0.1) / 25,
    hslider("[04]Ring[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 5, 0.5, 12, 0.1),
    hslider("[05]Lute Stop[style:knob][tooltip:Felt against the strings]", 0, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(l8, l4, spot, ring, lute) =
    l8 * wire(2048, f) + l4 * 0.7 * wire(1024, 2 * f) + back
    : in.hp1c(110) <: +(0.5 * in.bp2(420, 0.4)) : *(0.234 * in.level) : in.place(0.5)
with {
    f = max(in.bottom, in.pitch);
    t60 = in.ringing(ring * in.semi(0 - 5 * in.key) * (1 - 0.9 * lute), 0.12);
    // The quill lets go: a corner; the jacks allow only 4 dB between soft and hard keys
    wire(n, p) = in.struck(0.12 + 0.5 * lute, in.held(in.FS / p * spot)) * (in.vdb(4) * 5)
        : in.string(n, p, t60, 0.93 - 0.5 * lute);
    back = 0.25 * in.lp1c(2500, in.noise) * in.fall(0.03, 0.01, 1 - in.gate) * in.fall(8, 0.1, in.gate);
};
process = tone : voice;
effect = in.board;
