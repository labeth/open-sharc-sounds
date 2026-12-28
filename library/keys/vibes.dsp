// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872
// Bars are tuned to 1 : 4 : 10; N. Fletcher, T. Rossing, "The physics of musical instruments", ch. 19.
declare name "Vibraphone";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Struck metal bars over tubes with turning discs";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.vibes";
declare tags "mallet,poly,metal";
// High bars fade fast; the damper bar stops them all, unless the pedal holds it off
declare nvoices "8";

in = library("inst.lib");
fx = library("fx_base.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Mallet[style:knob][tooltip:Soft yarn to hard rubber]", 4, 0, 10, 0.1) / 10,
    hslider("[02]Ring[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 9, 1, 20, 0.1),
    hslider("[03]Damper[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 350, 40, 8000, 1) / 1000,
    hslider("[04]Tremolo[style:knob][tooltip:Depth of the turning discs]", 4, 0, 10, 0.1) / 10,
    hslider("[05]Trem Rate[style:knob][unit:Hz][tooltip:Speed of the discs]", 5, 0.5, 10, 0.1)));

// "Beat": the knob for the beat that the tremolo keeps to.
beat = hgroup("[02]Beat", fx.syncMenu(11));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(hard, ring, damp, trem, rate, sync) =
    hit <: 0.8 * in.ringc(f, t), 0.32 * high(3.98) * in.ringc(f * 3.98, t * 0.3), 0.13 * high(9.9) * in.ringc(f * 9.9, t * 0.08) :> *(0.164 * in.level) : in.dcblock
    : in.joined : in.place(0.7) : attach(_, trem), attach(_, fx.syncHz(sync, rate))
with {
    f = in.pitch;
    t = select2(in.on, min(damp, long), long) with { long = ring * in.semi(0 - 7 * in.key); };
    hit = in.mallet(in.span(2.4, 0.25, hard) * in.semi(0 - in.vtone(18))) * in.vdb(14);
    high(r) = f * r < 17000;
};
process = (tone, beat) : voice;
effect = in.tremolo1(fx.syncHz(beat, rate), depth) with { depth = tone : (!, !, !, _, !); rate = tone : (!, !, !, !, _); };
