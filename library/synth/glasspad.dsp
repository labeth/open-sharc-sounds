// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872
declare name "Glass Pad";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Soft sines with a shimmer of high partials that come and go";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.glasspad";
declare tags "pad,digital,poly";
declare nvoices "8";

in = library("inst.lib");
fx = library("fx_base.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Glass[style:knob][tooltip:Level of the high partials]", 5, 0, 10, 0.1) / 10,
    hslider("[02]Shimmer[style:knob][tooltip:How much the partials come and go]", 6, 0, 10, 0.1) / 10,
    hslider("[03]Speed[style:knob][unit:Hz][scale:log][tooltip:Speed of the shimmer]", 0.5, 0.05, 8, 0.01),
    hslider("[04]Breath[style:knob][tooltip:Air at the start of a note]", 3, 0, 10, 0.1) / 10,
    hslider("[05]Ensemble[style:knob][tooltip:Slow stereo chorus after the voices]", 5, 0, 10, 0.1) / 10));

// "Beat": the knob for the beat that the shimmer keeps to.
beat = hgroup("[02]Beat", fx.syncMenu(11));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(glass, shim, rate, breath, ens, sync, a, d, s, r) =
    (in.op(f, 1, soft) + 0.5 * in.op(f, near(2, 0.8), 0) * w(0.1)
     + bright * (0.4 * in.op(f, near(4, 1.6), 0) * w(0.4) + 0.3 * in.op(f, near(7, 2.6), 0) * w(0.7) + 0.25 * in.op(f, near(10, -5.2), 0) * w(0.9)) + air)
    * (amp * 0.0977 * in.level) : in.joined : in.place(0.9) : attach(_, ens), _
with {
    f = in.pitch;
    speed = fx.syncHz(sync, rate);
    near(r, d) = r + d / f;                                // a partial d Hz beside a multiple: it beats alike on all keys
    soft = 0.12 * in.gain * in.op(f, 1, 0);
    w(o) = 1 - shim * (0.5 + 0.5 * in.lfo(speed * (1 + 0.37 * o)));
    bright = glass * (0.3 + in.sq(in.gain) + in.mod) * in.held(min(1, 1400 / f));
    air = breath * in.bp2(min(9000, f * 4), 0.5, in.noise) * in.adsr(a, 0.5, 0, 0.2, in.gate);
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(16);
};
process = (tone, beat, in.envelope(120, 5000, 7, 1600)) : voice;
effect = in.ensemble(0.6, 1.5, wet) with { wet = tone : (!, !, !, !, _); };
