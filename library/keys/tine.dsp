// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873, REQ-SND-929, REQ-SND-930
// The pickup model follows F. Pfeifle, S. Bader, DAFx-15 and JASA 2016: the overtones come from the flux of the
// coil, not from the tine.
declare name "Tine Piano";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Electric piano with struck tines: bell-like when soft, barking when hard";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.tine";
declare tags "electric piano,poly,vintage";
declare nvoices "8";

in = library("inst.lib");
fx = library("fx_base.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Bark[style:knob][tooltip:Closeness of the pickup: overtones on hard notes]", 5, 0, 10, 0.1) / 10,
    hslider("[02]Bell[style:knob][tooltip:Level of the tine's own high ring]", 5, 0, 10, 0.1) / 10,
    hslider("[03]Pickup[style:knob][tooltip:From centred (hollow, octave up) to off centre (full)]", 6, 0, 10, 0.1) / 10,
    hslider("[04]Decay[style:knob][unit:s][scale:log][tooltip:Time to silence at middle C]", 7, 1, 20, 0.1),
    hslider("[05]Tremolo[style:knob][tooltip:Stereo tremolo after the voices]", 0, 0, 10, 0.1) / 10));
// "More knobs": the speed of the tremolo and the beat it keeps to, how fast a note stops, and the noise of
// the hammer.
more = hgroup("[02]More", (
    hslider("[01]Trem Rate[style:knob][unit:Hz][tooltip:Speed of the tremolo]", 4.5, 0.5, 10, 0.1),
    hslider("[02]Damper[style:knob][unit:ms][scale:log][tooltip:Time to silence after the key]", 160, 30, 2000, 1) / 1000,
    hslider("[03]Thump[style:knob][tooltip:Noise of hammer and key]", 3, 0, 10, 0.1) / 10,
    fx.syncMenu(14)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(bark, bell, place, dec, trem, rate, damp, thump, sync) =
    rod : hammer : loudness : sides : knobs
with {
    // "Rod and coil": a thin metal rod swings when the key strikes it, and a coil hears it as the one of a guitar does.
    // A soft key gives a round tone, a hard one barks.
    rod = pickup : in.dcblock;
    // "Hammer": adds the short knock of the hammer and the key.
    hammer = +(knock);
    // "Level": how loud the sound is on the unit, without a click when a key is struck again.
    loudness = *(0.414 * in.level) : in.joined;
    // "Left or right by the key": puts low keys more to the left and high keys more to the right.
    sides = in.place(0.4);
    // "For the tremolo": brings its two knobs along. The tremolo itself comes once, behind all keys.
    knobs = attach(_, trem), attach(_, fx.syncHz(sync, rate));
    f = in.pitch;
    t = dec * in.semi(0 - 7 * in.key);
    hit = in.vdb(20);
    e = in.fall(t, damp, in.gate) * hit;
    e2 = in.fall(t * 0.12, damp, in.gate) * in.sq(hit);
    // "The rod swings": the round tone of the rod, which fades by itself.
    // The second mode of the tine sits near 6.3 times the note and fades fast.
    swing = in.op(f, 1, 0) * e;
    high = in.high(6.27 * f) * e2 * bell * 0.13 * in.held(min(1, 2500 / f));
    // "Its bell tone": a high ring of the rod, which fades much sooner.
    ring = in.op(f, 6.27, 0) * high;
    // Its speed without that of the envelopes, which would click when a sounding note is struck again
    speed = in.op(f, 1, 0.25) * e + 3.135 * in.op(f, 6.27, 0.25) * high;
    // The coil gives the change of flux; the flux falls off to both sides of the magnet's tip
    d = 0.25 + 0.75 * place;
    reach = 0.35 + 2.0 * bark * in.held(min(1, 500 / f));
    x = (swing + 0.5 * ring) * reach + d * (0.35 + 0.65 * reach);
    flux = 1 / (1 + x * x * (1 + 0.3 * x * x));
    slope = 0 - x * (2 + 1.2 * x * x) * flux * flux;         // of the flux over x
    // "What the coil hears": how fast the pull of the magnet changes. The wider the rod swings, from a hard key or
    // much Bark, the more it bends the wave, and that is the bark.
    pickup = (0.42 * slope * speed * reach + ring * 0.35) * 0.9;
    // "Knock": a short, dull noise at the start.
    knock = in.lp1c(900, in.noise * in.decay(0.02, in.strike * in.sq(in.gain))) * thump * 0.4;
};
process = (tone, more) : voice;
effect = in.tremolo(rate, depth) with { depth = tone : (!, !, !, !, _); rate = more : (_, !, !, _) : \(hz, k).(fx.syncHz(k, hz)); };
