// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "FM Bass";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A two-stage FM voice made for short, tight bass notes";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.fmbass";
declare tags "fm,bass,poly";
declare nvoices "4";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Bite[style:knob][tooltip:Overtones at the start of a note]", 6, 0, 10, 0.1) / 10,
    hslider("[02]Body[style:knob][tooltip:Overtones that stay]", 3, 0, 10, 0.1) / 10,
    hslider("[03]Bite Decay[style:knob][unit:ms][scale:log][tooltip:Time for the bite to fade]", 160, 10, 3000, 1) / 1000,
    nentry("[04]Bite Ratio[style:knob][tooltip:Overtone that bites]", 3, 1, 9, 1),
    hslider("[05]Growl[style:knob][tooltip:Feedback of the body]", 3, 0, 10, 0.1) / 40));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(bite, body, bd, br, fb, a, d, s, r) =
    (in.op(f, 1, m1 + m2) + 0.35 * in.op(f, 0.5, 0)) * (amp * 0.249 * in.level) : in.dcblock : in.joined : in.place(0.2)
with {
    f = in.pitch;
    v = 0.3 + 0.9 * in.sq(in.gain);
    m1 = in.op(f, br, 0) * in.fall(bd, r, in.gate) * in.index(f, br, 0.8 * bite * v);
    m2 = in.opfb(f, 1, fb) * in.index(f, 1, 0.55 * body * (0.6 + 0.5 * v) + 0.4 * in.mod);
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(16);
};
process = (tone, in.envelope(1, 1800, 3, 80)) : voice;
