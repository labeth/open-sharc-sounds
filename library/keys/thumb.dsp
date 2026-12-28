// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872
// A clamped tongue has its overtones at 6.27 and 17.5 times the note; Fletcher and Rossing, ch. 2. The key up does
// not damp it.
declare name "Thumb Piano";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Plucked metal tongues on a wooden box, with a little buzz";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.thumb";
declare tags "kalimba,poly,plucked";
// High tongues die fast, and tongues have no dampers
declare helix_test "release=-20";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Thumb[style:knob][tooltip:Flesh to nail]", 4, 0, 10, 0.1) / 10,
    hslider("[02]Ring[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 2.2, 0.2, 8, 0.1),
    hslider("[03]Tongue[style:knob][tooltip:Level of the high ring of the tongue]", 4, 0, 10, 0.1) / 10,
    hslider("[04]Box[style:knob][tooltip:Resonance of the wood]", 5, 0, 10, 0.1) / 10,
    hslider("[05]Buzz[style:knob][tooltip:Rattle of the rings on the tongues]", 0, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(nail, ring, tongue, box, buzz) =
    hit <: 0.8 * in.ringc(f, t), tongue * 0.75 * high(6.27) * in.ringc(f * 6.27, t * 0.12), tongue * 0.25 * high(17.5) * in.ringc(f * 17.5, t * 0.05),
           box * 0.35 * in.ring(190, 0.09), box * 0.35 * in.ring(430, 0.05) :> rattle : *(0.225 * in.level) : in.dcblock : in.joined : in.place(0.6)
with {
    f = in.pitch;
    t = ring * in.semi(0 - 7 * in.key);
    high(r) = f * r < 17000;
    hit = in.mallet(in.span(2.2, 0.2, nail) * in.semi(0 - in.vtone(18))) * in.vdb(14);
    rattle(x) = x + buzz * 1.2 * in.hp1c(2500, max(0, x - 0.12) * (1 + in.noise));
};
process = tone : voice;
effect = in.board;
