// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Four Operator";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Four sine operators that modulate each other in eight arrangements: bells, brass, basses, electric pianos";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.fourop";
declare tags "fm,digital,poly";
declare nvoices "8";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    nentry("[01]Algorithm[style:menu{'4>3>2>1':0;'3+4>2>1':1;'4>3>1 2>1':2;'2>1 4>3':3;'4>1 4>2 4>3':4;'4>3 2 1':5;'2+3+4>1':6;'1 2 3 4':7}][tooltip:Which operator bends which; sums are heard]", 3, 0, 7, 1),
    hslider("[02]Brightness[style:knob][tooltip:Depth of all modulation]", 5, 0, 10, 0.1) / 5,
    hslider("[03]Feedback[style:knob][tooltip:Operator 4 bends itself, towards a saw and noise]", 2, 0, 10, 0.1) / 40,
    hslider("[04]Mod Decay[style:knob][unit:ms][scale:log][tooltip:Time for the modulation to fade]", 900, 10, 10000, 1) / 1000,
    hslider("[05]Mod Sustain[style:knob][tooltip:Modulation left while the key is held]", 3, 0, 10, 0.1) / 10));
ratios = hgroup("[02]Ratios", (
    hslider("[01]Ratio 1[style:knob][tooltip:Frequency of operator 1 in multiples of the note]", 1, 0.5, 16, 0.5),
    hslider("[02]Ratio 2[style:knob][tooltip:Frequency of operator 2]", 1, 0.5, 16, 0.5),
    hslider("[03]Ratio 3[style:knob][tooltip:Frequency of operator 3]", 1, 0.5, 16, 0.5),
    hslider("[04]Ratio 4[style:knob][tooltip:Frequency of operator 4]", 14, 0.5, 16, 0.5),
    hslider("[05]Detune[style:knob][unit:cent][tooltip:Operators 3 and 4 against 1 and 2]", 3, 0, 50, 0.1)));
levels = hgroup("[03]Levels", (
    hslider("[01]Level 2[style:knob][tooltip:Level of operator 2]", 5, 0, 10, 0.1) / 10,
    hslider("[02]Level 3[style:knob][tooltip:Level of operator 3]", 7, 0, 10, 0.1) / 10,
    hslider("[03]Level 4[style:knob][tooltip:Level of operator 4]", 2, 0, 10, 0.1) / 10,
    hslider("[04]Velocity[style:knob][tooltip:How much a hard touch brightens]", 6, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(alg, bright, fb, md, ms, r1, r2, r3, r4, det, l2, l3, l4, vel, a, d, s, r) =
    out * (amp * 0.131 * in.level) : in.dcblock : in.joined : in.place(0.5)
with {
    f = in.pitch;
    is(k) = alg == k;
    c = in.cent(det);
    me = in.adsr(a * 0.5, md, ms, r, in.gate) * bright * (1 + 0.5 * in.mod) * (1 - vel + vel * in.sq(in.gain) * 1.6);
    // A level is a loudness where the operator is heard, up to 0.9 turns where it modulates
    depth(k, l, heard) = select2(heard, me * in.index(f, k, 0.9 * l), l);
    heard2 = (alg == 4) | (alg == 5) | (alg == 7);
    heard3 = (alg > 2) & (alg != 6);
    o4 = in.opfb(f, r4 * c, fb) * depth(r4, l4, is(7));
    o3 = in.op(f, r3 * c, o4 * (is(0) | is(2) | is(3) | is(4) | is(5))) * depth(r3, l3, heard3);
    o2 = in.op(f, r2, o3 * is(0) + (o3 + o4) * is(1) + o4 * is(4)) * depth(r2, l2, heard2);
    o1 = in.op(f, r1, o2 * (alg < 4) + o3 * is(2) + o4 * is(4) + (o2 + o3 + o4) * is(6));
    out = o1 + o2 * heard2 + o3 * heard3 + o4 * is(7);
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(22);
};
process = (tone, ratios, levels, in.envelope(2, 3000, 3, 300)) : voice;
