// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873, REQ-SND-926, REQ-SND-929
declare name "Funk Strings";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Struck strings under two pickups: percussive, nasal, made for sixteenth notes";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.funkstrings";
declare tags "struck,poly,funk,string";
declare nvoices "6";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    nentry("[01]Pickup[style:menu{'Neck':0;'Bridge':1;'Both':2;'Both Thin':3}][tooltip:Which pickups are heard; thin has them against each other]", 2, 0, 3, 1),
    hslider("[02]Brightness[style:knob][tooltip:Treble of the string and the tangent]", 7, 0, 10, 0.1) / 10,
    hslider("[03]Mute[style:knob][tooltip:Damping of the strings while the key is held]", 2, 0, 10, 0.1) / 10,
    hslider("[04]Low Cut[style:knob][unit:Hz][scale:log][tooltip:High-pass filter]", 90, 20, 1500, 1),
    hslider("[05]Drive[style:knob][tooltip:Overload of the preamplifier]", 2, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(sel, bright, mute, cut, drv) =
    coils : in.hp1c(cut) : *(0.6 * (1 + 7 * drv)) : in.sat : *(0.305 / (1 + 3 * drv) * in.level) : in.joined : in.place(0.3)
with {
    f = max(in.bottom, in.pitch);
    t60 = min(in.span(5, 0.25, mute) * in.semi(0 - 7 * in.key), 0.05 / max(0.001, felt));
    // How far the damper is in the string. It lands while the wave goes round once, or in 3 ms, for a loss that is
    // there at once cuts a step into the wave; a stroke lifts it
    felt = (+(min(f, 333) / in.FS) : min(1) : *(1 - in.on)) ~ _;
    hit = in.mallet(in.span(1.6, 0.25, bright) * in.semi(0 - in.vtone(14))) * in.vdb(18.5) * 9;
    s = in.string(2048, f, t60, 0.45 + 0.5 * bright, hit) : in.comb(2048, f, 0.11);
    // Each pickup hears the string at one place: the wave and its reflection
    coils = in.pick(4, sel, (neck, bridge, 0.7 * (neck + bridge), 0.7 * (neck - 2.2 * bridge)));
    neck = in.comb(2048, f, 0.29, s);
    bridge = 1.3 * in.comb(2048, f, 0.09, s);
};
process = tone : voice;
