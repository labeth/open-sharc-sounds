// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-872, REQ-SND-873
declare name "Rolling Bass";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two saws that beat against each other through a moving notch: dark, rolling bass";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.rollingbass";
declare tags "bass,mono,detuned";
declare nvoices "1";

in = library("inst.lib");

tone = hgroup("[01]Tone", (
    hslider("[01]Beat[style:knob][unit:cent][tooltip:Detuning: the speed of the roll]", 18, 0, 80, 0.1),
    hslider("[02]Cutoff[style:knob][unit:Hz][scale:log][midi:ctrl 74][tooltip:Low-pass filter]", 700, 60, 8000, 1),
    hslider("[03]Notch[style:knob][tooltip:Depth of a notch that wanders through the sound]", 6, 0, 10, 0.1) / 10,
    hslider("[04]Drive[style:knob][tooltip:Overload]", 5, 0, 10, 0.1) / 10,
    hslider("[05]Sub[style:knob][tooltip:Clean sine under the saws]", 6, 0, 10, 0.1) / 10));
glide = hgroup("[02]Play", hslider("[01]Glide[style:knob][unit:ms][scale:log][tooltip:Time to slide between notes]", 40, 1, 2000, 1) / 1000);
legato = checkbox("legato");

// "One key": makes the whole tone; only one key sounds at a time.
voice(beat, cut, notch, drv, sub, gl, a, d, s, r) =
    in.saw(f * in.cent(0.5 * beat)) - in.saw(f * in.cent(0 - 0.5 * beat)) * 0.95 + 0.5 * in.saw(f * 1.0012)
    : in.hp1c(f * 1.4) <: -(notch * in.bp2(400 * in.semi(16 * in.lfo(0.23)), 0.7)) : in.lp2(fc, 1)
    : *((0.35 + 3 * push) * amp) : in.sat : *(0.5 / in.sat(0.8 + 3 * push)) : +(0.55 * sub * in.osc(f) * amp) : *(0.235 * in.level) : in.dcblock : in.joined <: _, _
with {
    f = in.pitchg(gl);
    push = in.slew(0.005, drv) * in.held(min(1, (420 / f) ^ 2));   // high notes overloaded as much would alias
    fc = min(12000, cut * in.semi(in.vtone(24) + 24 * in.mod));
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(16.5);
};
process = (tone, glide, in.envelope(4, 2000, 9, 120)) : voice : attach(_, legato), _;
