// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873, REQ-SND-929, REQ-SND-930
// Sources: F. Pfeifle, DAFx-17 (reed piano: the electrostatic pickup makes the overtones).
declare name "Reed Piano";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Electric piano with struck steel reeds: reedy, warm, growling when hard";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.reed";
declare tags "electric piano,poly,vintage";
declare nvoices "8";

in = library("inst.lib");
fx = library("fx_base.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Growl[style:knob][tooltip:Closeness of the reed to its pickup: overtones on hard notes]", 5, 0, 10, 0.1) / 10,
    hslider("[02]Brightness[style:knob][unit:Hz][scale:log][tooltip:Treble of pickup and amplifier]", 3500, 500, 10000, 1),
    hslider("[03]Decay[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 4.5, 0.5, 12, 0.1),
    hslider("[04]Tremolo[style:knob][tooltip:Volume tremolo after the voices]", 3, 0, 10, 0.1) / 10,
    hslider("[05]Trem Rate[style:knob][unit:Hz][tooltip:Speed of the tremolo]", 5.6, 0.5, 10, 0.1)));
// "More knobs": how fast a note stops, how rough it gets, and the beat of the tremolo.
more = hgroup("[02]More", (
    hslider("[01]Damper[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 90, 20, 2000, 1) / 1000,
    hslider("[02]Drive[style:knob][tooltip:Overload of the built-in amplifier]", 2, 0, 10, 0.1) / 10,
    fx.syncMenu(13)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(growl, bright, dec, trem, rate, damp, drv, sync) =
    plate : in.joined : in.dcblock : in.lp1c(bright * in.semi(in.vtone(14))) : *(1.1 * in.level) : in.place(0.3) : attach(_, trem), _ : attach(_, fx.syncHz(sync, rate)), attach(_, drv)
with {
    f = in.pitch;
    t = dec * in.semi(0 - 8 * in.key);
    hit = in.vdb(16);
    reed = in.op(f, 1, 0) * in.fall(t, damp, in.gate) * hit + 0.05 * in.high(6.3 * f) * in.op(f, 6.3, 0) * in.fall(t * 0.05, damp, in.gate) * in.sq(hit);
    // A condenser whose gap the reed changes: 1 / gap is steeper on the near side
    a = (0.2 + 0.68 * growl) * in.held(min(1, 900 / f));
    plate = 0.5 * reed * (1 - a * 0.4) / (1 - a * reed);
};
process = (tone, more) : voice;
effect = par(i, 2, drive) : in.tremolo1(fx.syncHz(sync, rate), depth) with {
    depth = tone : (!, !, !, _, !); rate = tone : (!, !, !, !, _); drv = more : (!, _, !); sync = more : (!, !, _);
    drive(x) = 0.309 * in.sat(x * (1 + 4 * drv)) / (1 + 2.2 * drv);
};
