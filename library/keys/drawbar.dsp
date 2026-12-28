// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-873
// Keys are not velocity-sensitive, as on the instrument; the percussion follows velocity a little.
// Wheel ratios are the equal-tempered ones of a gear generator. Rotor: J. O. Smith and others, DAFx-02.
declare name "Drawbar Organ";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Nine drawbars, percussion and key click through a rotating speaker";
declare helix_class "keys";
declare helix_module "org.openhelix.keys.drawbar";
declare tags "organ,poly,rotary,vintage";
// The lowest drawbars sound an octave and a fifth under the key, which misleads a single pitch figure;
// test_instruments.py measures the tuning
declare helix_test "nopitch";
declare nvoices "10";

in = library("inst.lib");

bars1 = hgroup("[01]Low Bars", (
    hslider("[01]Bar 16[style:knob][tooltip:Drawbar of the 16 foot pipe]", 8, 0, 8, 1),
    hslider("[02]Bar 5 1/3[style:knob][tooltip:Drawbar of the 5 1/3 foot pipe]", 8, 0, 8, 1),
    hslider("[03]Bar 8[style:knob][tooltip:Drawbar of the 8 foot pipe]", 8, 0, 8, 1),
    hslider("[04]Bar 4[style:knob][tooltip:Drawbar of the 4 foot pipe]", 0, 0, 8, 1),
    hslider("[05]Bar 2 2/3[style:knob][tooltip:Drawbar of the 2 2/3 foot pipe]", 0, 0, 8, 1)));
bars2 = hgroup("[02]High Bars", (
    hslider("[01]Bar 2[style:knob][tooltip:Drawbar of the 2 foot pipe]", 0, 0, 8, 1),
    hslider("[02]Bar 1 3/5[style:knob][tooltip:Drawbar of the 1 3/5 foot pipe]", 0, 0, 8, 1),
    hslider("[03]Bar 1 1/3[style:knob][tooltip:Drawbar of the 1 1/3 foot pipe]", 0, 0, 8, 1),
    hslider("[04]Bar 1[style:knob][tooltip:Drawbar of the 1 foot pipe]", 0, 0, 8, 1)));
more = hgroup("[03]Attack", (
    nentry("[01]Percussion[style:menu{'Off':0;'Second':1;'Third':2}][tooltip:Decaying overtone at the start of each note]", 2, 0, 2, 1),
    hslider("[02]Perc Decay[style:knob][unit:ms][scale:log][tooltip:Time for the percussion to fade]", 350, 80, 2000, 1) / 1000,
    hslider("[03]Key Click[style:knob][tooltip:Noise of the key contacts]", 3, 0, 10, 0.1) / 10));
out = hgroup("[03]Attack", hslider("[04]Out[style:knob][unit:dB][tooltip:Output level]", 0, -24, 12, 0.5));
rotor = hgroup("[04]Rotor", (
    nentry("[01]Rotor[style:menu{'Off':0;'Slow':1;'Fast':2}][tooltip:Speed of the rotating speaker; the wheel or pressure turns slow to fast]", 1, 0, 2, 1),
    hslider("[02]Distance[style:knob][tooltip:Microphones close (deep) to far]", 4, 0, 10, 0.1) / 10,
    hslider("[03]Drive[style:knob][tooltip:Overload of the valve amplifier]", 3, 0, 10, 0.1) / 10));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(b0, b1, b2, b3, b4, b5, b6, b7, b8, perc, pd, click, vol, rot, dist, drv) =
    (wheels * contact + percussion + noise) * 0.16 <: attach(_, vol + rot + dist + drv), _
with {
    f = in.held(in.freq * in.semi(in.bend));                // no vibrato: the wheel turns the speaker
    // The wheels of a gear generator: octaves of three phases, the note, its tempered fifth and third
    wheels = w(0.5, b0, c1) + w(1.4983, b1, g1) + w(1, b2, c2) + w(2, b3, c4) + w(2.9966, b4, g2) + w(4, b5, c8)
        + w(5.0397, b6, in.cosc(in.phase(step(5.0397)))) + w(5.9932, b7, g4) + w(8, b8, twice(c8));
    step(r) = in.held(f * r / in.FS);
    twice(c) = 2 * c * c - 1;
    c1 = in.cosc(in.phase(step(0.5))); c2 = twice(c1); c4 = twice(c2); c8 = twice(c4);
    g1 = in.cosc(in.phase(step(1.4983))); g2 = twice(g1); g4 = twice(g2);
    // A drawbar step is 3 dB; the generator has no wheels over 6 kHz, they fall silent here
    w(r, b, wheel) = wheel * in.held((b > 0.5) * in.db(3 * (b - 8)) * in.clamp(0, 1, (7500 - r * f) * 0.0007));
    contact = in.adsr(0.0025, 1, 1, 0.012, in.gate);
    percussion = (perc > 0.5) * select2(perc > 1.5, c4, g2) * in.fall(pd, 0.03, in.gate) * 1.3 * in.vdb(6);
    noise = click * 1.6 * in.bp2(2600, 1, in.noise) * (in.fall(0.008, 0.005, in.gate) + 0.5 * in.fall(0.006, 0.005, 1 - in.gate) * (contact > 0.001));
};
process = (bars1, bars2, more, out, rotor) : voice;
effect = par(i, 2, valve) : in.rotary(speed, dist, speed > 0.5) with {
    speed = rotor : (_, !, !) : \(k).(select2((k > 0.5) & (in.mod > 0.5), k, 2)); dist = rotor : (!, _, !); drv = rotor : (!, !, _);
    valve(x) = 0.147 * in.loud(in.db(out)) * in.sat(x * (1 + 5 * drv)) / (1 + 2.6 * drv);
};
