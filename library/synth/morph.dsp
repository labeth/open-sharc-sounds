// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Morph Wave";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A wave that scans through its overtones like a table of spectra, swept by envelope and LFO";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.morph";
declare tags "wavetable,digital,poly";
declare nvoices "8";

in = library("inst.lib");
fx = library("fx_base.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Position[style:knob][tooltip:Place in the row of waves]", 2, 0, 10, 0.01) / 10,
    hslider("[02]Env Scan[style:knob][tooltip:How far the envelope moves the place]", 3, -10, 10, 0.1) / 10,
    hslider("[03]LFO Scan[style:knob][tooltip:How far the LFO moves the place]", 1, 0, 10, 0.1) / 20,
    hslider("[04]LFO Rate[style:knob][unit:Hz][scale:log][tooltip:Speed of the LFO]", 0.4, 0.05, 12, 0.01),
    hslider("[05]Width[style:knob][tooltip:Narrow resonance to a full spectrum]", 5, 0, 10, 0.1) / 10));
// "More knobs": how long the tone moves on after a key, a second wave beside the first, and the beat of the
// movement.
shape = hgroup("[02]Shape", (
    hslider("[01]Scan Decay[style:knob][unit:ms][scale:log][tooltip:Time of the envelope's scan]", 1200, 20, 10000, 1) / 1000,
    hslider("[02]Second[style:knob][tooltip:A second wave, further on in the row]", 4, 0, 10, 0.1) / 10,
    hslider("[03]Detune[style:knob][unit:cent][tooltip:Second wave against the first]", 6, 0, 50, 0.1),
    fx.syncMenu(14)));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(pos, es, ls, lr, width, sd, second, det, sync, a, d, s, r) =
    (wave(1, place) + second * wave(in.cent(det), place + 0.18)) * (amp * 0.128 * in.level) : in.dcblock : in.joined : in.place(0.6)
with {
    f = in.pitch;
    place = pos + es * in.adsr(0.004, sd, 0, r, in.gate) * (0.3 + 0.9 * in.gain) + ls * in.lfo(fx.syncHz(sync, lr)) + 0.3 * in.mod;
    // A window on the phase, wide for few overtones, times a pair of harmonics; plus the note itself
    wave(k, x) = in.formant(f * k, fc, p, in.sq(w) * w) + 0.5 * in.cosc(p) with {
        p = in.phase(in.held(f * k / in.FS));
        fc = min(9000, f * k * in.semi(54 * in.held(in.clamp(0, 1, x))));
        w = 1 - 0.5 * (1 - in.cosc(p)) * (0.25 + 0.75 * width);
    };
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(20);
};
process = (tone, shape, in.envelope(5, 2500, 6, 400)) : voice;
