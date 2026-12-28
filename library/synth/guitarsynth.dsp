// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-877
declare name "Guitar Synth";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A synthesiser that follows a guitar: no MIDI, play one note at a time";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.guitarsynth";
declare tags "guitar synth,mono,tracking";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Filter frequency for a soft note]", 500, 60, 8000, 1),
    hslider("[02]Touch[style:knob][unit:semitones][tooltip:How far hard picking opens the filter]", 36, 0, 60, 1),
    hslider("[03]Resonance[style:knob][tooltip:Emphasis at the filter frequency]", 4, 0, 10, 0.1) / 10,
    hslider("[04]Sub[style:knob][tooltip:Square one octave down]", 5, 0, 10, 0.1) / 10,
    hslider("[05]Guitar[style:knob][tooltip:Level of the guitar itself]", 0, 0, 10, 0.1) / 10));
more = hgroup("[02]More", (
    nentry("[01]Octave[style:menu{'-1':-1;'0':0;'+1':1}][tooltip:Octave of the synthesiser]", 0, -1, 1, 1),
    hslider("[02]Fifth[style:knob][tooltip:A second saw a fifth higher]", 0, 0, 10, 0.1) / 10,
    hslider("[03]Glide[style:knob][unit:ms][scale:log][tooltip:Time to slide between notes]", 8, 1, 1000, 1) / 1000,
    hslider("[04]Attack[style:knob][unit:ms][scale:log][tooltip:Swells in over this time]", 2, 1, 2000, 1) / 1000,
    hslider("[05]Gate[style:knob][unit:dB][tooltip:Level under which the synthesiser is silent]", -55, -80, -20, 1)));

synth(cut, touch, res, sub, dry, oct, fifth, gl, a, thr, x) =
    (in.saw(f) + fifth * in.saw(f * 1.4983) + sub * in.vco(1, 0.5, 0.5 * f)) : in.lp2(fc, 2 - 1.8 * res)
    : *(amp * 0.36 * in.level) : in.dcblock : +(dry * x) <: _, _
with {
    low = in.lp1c(1200, in.hp1c(60, x));
    peak = abs(x) : (\(e, u).(max(u, e * in.held(in.db(0 - 60 / (0.35 * in.FS)))))) ~ _;
    loud = 20 * log10(max(peak, 0.00001));
    open = in.adsr(a, 1, 1, 0.06, loud > thr);
    // Pitch: rising zero crossings of the string's fundamental, which a filter that follows the
    // pitch lifts out of the overtones. A period counts when two in a row agree within 6 %.
    hz = track ~ _ with {
        track(before) = in.lp2(max(70, before) * 1.15, 0.6, low) : in.lp1c(max(70, before) * 1.15) : period;
        period(y) = in.hold(good, in.FS / max(20, len)) : max(70) : min(1500) with {
            up = (y >= 0) & (y' < 0);
            part = y / max(1e-9, y - y');                 // how long ago, in samples
            count = (\(c).(select2(up', c + 1, 1))) ~ _;
            len = in.hold(up, count - part + in.hold(up, part)');
            last = in.hold(up, len');
            good = up & (abs(len - last) < 0.06 * len) & (loud > thr);
        };
    };
    f = in.held(in.slide(gl, hz)) * in.pick(3, oct + 1, (0.5, 1, 2));
    amp = open * in.slew(0.004, min(1, peak * 2.2));
    fc = min(15000, cut * in.semi(touch * in.slew(0.004, in.clamp(0, 1.2, 1 + loud / 36))));
};
process(x) = (tone, more, x) : synth;
