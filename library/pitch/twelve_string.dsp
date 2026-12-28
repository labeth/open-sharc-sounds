// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Twelve String";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Pairs every string with a second one: an octave above for the low strings, a detuned unison for the high ones. A light shifter for notes and small moves; whole chords are cleaner in the Chord Shifter.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.twelve_string";
declare tags "pitch,octave,detune,doubler";

fx = library("fx_pitch.lib");
track = fx.trackK;
amount = hslider("[11]Octave[style:knob][unit:%][tooltip:Level of the octave strings]", 45, 0, 100, 1) * 0.01;
uni = hslider("[12]Unison[style:knob][unit:%][tooltip:Level of the doubled strings]", 50, 0, 100, 1) * 0.01;
tune = hslider("[13]Tuning[style:knob][unit:ct][tooltip:How far the pairs are out of tune]", 7, 0, 25, 0.1);
split = hslider("[14]Split[style:knob][unit:Hz][scale:log][tooltip:Low strings get octaves, high ones unisons; the octaves fade out from twice this on]", 300, 120, 1000, 1);
strum = hslider("[15]Strum[style:knob][unit:ms][tooltip:The second string is struck later]", 9, 0, 30, 0.1);
bright = hslider("[21]Bright[style:knob][unit:%][tooltip:Shine of the added strings]", 60, 0, 100, 1) * 0.01;

// "The other six strings": adds a second string to each: an octave higher for the low notes, the same pitch
// for the high ones, a little late.
add(x) = (o * fx.smo(1.5 * amount) + u * fx.smo(uni))
  : fx.lo1(3000, 1.0, fx.smo(fx.db(-3.0 + 9.0 * bright)))
  : fx.dll(1500, fx.ms2s(fx.smoms(60, strum)))
with { lo = fx.lp2(split, x); hi = x - lo;
  o = fx.pshift(fx.splicelag(track, x), fx.semis(12.0 + 0.01 * tune), x) : fx.hp1(150)
  : fx.lp2(4.0 * split); u = fx.pshift(fx.splicelagn(1, 0, hi), fx.semis(0.01 * tune), hi); };
process = fx.direct(1.0, (add <: *(0.75), _)) : fx.out2(fx.levelK(16) - 1.5);
