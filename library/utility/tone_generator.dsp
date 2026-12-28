// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-841
declare name "Tone Generator";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Sine, triangle, saw, noise or a sweep at an exact level, for checking a chain, a cable or a room.";
declare helix_class "utility";
declare helix_module "org.openhelix.utility.tone_generator";
declare tags "utility,test,oscillator,noise,generator";
// It is a source: sound without input is its purpose.
declare helix_test "silent,level=-20:-10,tail=0";

fx = library("fx_osc.lib");
wave = nentry("[11]Wave[style:menu{'Sine':0;'Triangle':1;'Saw':2;'White Noise':3;'Pink Noise':4;'Sweep':5}][tooltip:Kind of signal]", 0, 0, 5, 1) : int;
freq = hslider("[12]Frequency[style:knob][unit:Hz][scale:log][tooltip:Pitch of the tone]", 440, 20, 16000, 0.1);
level = hslider("[13]Level[style:knob][unit:dB][tooltip:Peak level of the tone]", -12, -80, 0, 0.1);
run = 1 - checkbox("[14]Off[tooltip:Silences the generator]");
thru = checkbox("[15]Through[tooltip:The input passes beside the tone]");

// one sweep from 20 Hz to 20 kHz takes 10 s
f = select2(wave == 5, freq, 20.0 * fx.xp2(9.9658 * fx.phasor(0.1) - 5.0) * 32.0) : fx.smo;
ph = fx.phasor(f);
white = fx.noise(1);
// all run; the chosen one is faded in
on(i) = *(fx.lag(float(wave == i)));
// From 1 kHz on triangle and saw are sums of the harmonics below 21 kHz, which leaves nothing to fold back:
// sin(k x) = 2 cos(x) sin((k - 1) x) - sin((k - 2) x), the terms two and two. Their levels
// follow the knob in blocks: the ones that come and go stand at 20 kHz.
N = 20;
sines = seq(k, N, term(k + 1)) : !, !, !, _, _
with { term(k, c, a, b, tri, saw) = c, c * a - b, a, tri + a * w * odd(k) / k, saw + a * w
  with { w = fx.clamp(0.0, 1.0, 21.0 - 0.001 * k * freq) / k; };
  odd(k) = (k % 2) * (1 - 2 * ((k / 2 : int) % 2)); };
high = fx.clamp(0.0, 1.0, 0.004 * f - 3.0);
// sinq is minus the sine: turned over here, so that these are in step with trip and polysaw where both fade over.
summed = -2.0 * fx.sinq(fx.shift(0.25, ph)), 0.0 - fx.sinq(ph), 0.0, 0.0, 0.0 : sines : *(0.81056947), *(-0.63661977);
waves = fx.trip(fx.shift(0.25, ph)), fx.polysaw(ph, f / fx.FS), summed
  : \(t, s, tt, ss).(fx.mix(t, tt, high), fx.mix(s, ss, high));
gen = (fx.sinq(ph) <: on(0), on(5)), (waves : on(1), on(2)),
  (white : on(3)), (fx.pink(white) : on(4)) :> _;
g = fx.smo(fx.db(level) * run);
process = *(fx.smo(float(thru))), *(fx.smo(float(thru))) : +(gen * g), +(gen * g);
