// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873, REQ-SND-926, REQ-SND-929
declare name "Pluck String";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A plucked string model from nylon to steel, with body";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.pluckstring";
declare tags "pluck,string,physical,poly";
declare nvoices "6";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Pick Place[style:knob][tooltip:From the bridge (thin) to the middle (round)]", 3, 0.5, 10, 0.1) / 20,
    hslider("[02]Brightness[style:knob][tooltip:Treble of the pick and the string]", 6, 0, 10, 0.1) / 10,
    hslider("[03]Ring[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 4, 0.2, 12, 0.1),
    hslider("[04]Damp[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 200, 20, 5000, 1) / 1000,
    hslider("[05]Body[style:knob][tooltip:Resonance of a wooden box]", 5, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(spot, bright, ring, damp, body) =
    burst * in.held(in.hold(in.strike, in.vdb(13) * in.db(1.5 * min(2, in.key)))) : in.string(2048, f, t60, 0.35 + 0.6 * bright) : in.comb(2048, f, spot) <: _, body * (1.6 * in.bp2(105, 0.25) , 0.9 * in.bp2(215, 0.3) :> _) :> in.dcblock
    : *(0.283 * in.level) : in.place(0.8)
with {
    f = max(in.bottom, in.pitch);
    t60 = in.ringing(ring * in.semi(0 - 6 * in.key), damp);
    len = in.FS / f;
    // One period of noise, softer for a soft touch
    burst = in.lp1c(min(15000, 500 * in.semi(60 * bright + in.vtone(30))), in.noise * env) with {
        env = in.slew(0.0002, left > 0);
        left = (\(c).(select2(in.strike, max(0, c - 1), len))) ~ _;
    };
};
process = tone : voice;
effect = in.board;
