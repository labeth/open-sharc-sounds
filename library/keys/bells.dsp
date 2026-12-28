// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872
// Partials: free bars (glockenspiel), long tubes heard at a missing fundamental, minor-third church bells; Fletcher and
// Rossing, "The physics of musical instruments", ch. 19 and 21. Inharmonic by design.
declare name "Bell Keys";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Struck bells from celesta to tower: five partials with their own decays";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.bells";
declare tags "bell,mallet,poly";
// A bell has no harmonic series, and a tower bell rings on after the key
declare helix_test "nopitch,release=-14";
declare nvoices "12";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    nentry("[01]Bell[style:menu{'Celesta':0;'Glockenspiel':1;'Tubes':2;'Church':3}][tooltip:Partials of the bell]", 0, 0, 3, 1),
    hslider("[02]Hammer[style:knob][tooltip:Soft to hard]", 5, 0, 10, 0.1) / 10,
    hslider("[03]Ring[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 6, 0.3, 20, 0.1),
    hslider("[04]Damper[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 1200, 40, 15000, 1) / 1000,
    hslider("[05]Overtones[style:knob][tooltip:Level of the partials over the note]", 5, 0, 10, 0.1) / 5));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(bell, hard, ring, damp, over) =
    hit <: mode(1, 0.8, 1), over * mode(r1, 0.45, 0.6), over * mode(r2, 0.36, 0.45), over * mode(r3, 0.28, 0.3), over * mode(r4, 0.2, 0.2)
    :> *(0.124 * in.level) : in.dcblock : in.joined : in.place(0.7)
with {
    f = in.pitch;
    // The partial heard as the note is 1; tubes and church bells have some under it
    r1 = in.pick(4, bell, (4, 2.76, 0.668, 0.5));
    r2 = in.pick(4, bell, (2.01, 5.4, 1.34, 1.2));
    r3 = in.pick(4, bell, (6.7, 8.93, 1.67, 1.5));
    r4 = in.pick(4, bell, (9.5, 13.3, 2.02, 2.0));
    long = ring * in.semi(0 - 6 * in.key);
    mode(r, g, k) = in.ringc(f * r, select2(in.on, min(damp, long * k), long * k)) : *(g * (f * r < 17000));
    hit = in.mallet(in.span(1.5, 0.1, hard) * in.semi(0 - in.vtone(24))) * in.vdb(14);
};
process = tone : voice;
