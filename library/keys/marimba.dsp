// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872
// Mode ratios: N. Fletcher, T. Rossing, "The physics of musical instruments", ch. 19. Wooden bars ring out by
// themselves: the key up does not damp them.
declare name "Marimba";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Wooden bars over tubes: warm, dry, quickly gone";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.marimba";
declare tags "mallet,poly,wood";
// High bars die within a tenth of a second, and bars have no dampers
declare helix_test "release=-20";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Mallet[style:knob][tooltip:Soft yarn to hard wood]", 4, 0, 10, 0.1) / 10,
    hslider("[02]Ring[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 1.3, 0.1, 6, 0.01),
    hslider("[03]Tube[style:knob][tooltip:Level of the resonating tube]", 6, 0, 10, 0.1) / 10,
    hslider("[04]Knock[style:knob][tooltip:Sound of the mallet on wood]", 4, 0, 10, 0.1) / 10,
    nentry("[05]Bar[style:menu{'Marimba':0;'Xylophone':1}][tooltip:Second overtone at 4 times the note or at 3 times]", 0, 0, 1, 1)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(hard, ring, tube, knock, bar) =
    hit <: (0.7 + 0.5 * tube) * in.ringc(f, t), 0.4 * high(r2) * in.ringc(f * r2, t * 0.22), 0.2 * high(9.2) * in.ringc(f * 9.2, t * 0.07),
           knock * 0.28 * in.ring(740, 0.03), knock * 0.28 * in.ring(1610, 0.02) :> *(0.2 * in.level) : in.dcblock : in.joined : in.place(0.8)
with {
    f = in.pitch;
    r2 = select2(bar, 3.93, 3);
    t = ring * in.semi(0 - 11 * in.key);
    hit = in.mallet(in.span(2, 0.15, hard) * in.semi(0 - in.vtone(20))) * in.vdb(14);
    high(r) = f * r < 17000;
};
process = tone : voice;
