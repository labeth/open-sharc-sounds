// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Analog Octaver";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "One and two octaves below a single note, made by dividing the string's own waveform: fat, a little rude, mono only.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.analog_octaver";
declare tags "pitch,octave,mono,vintage";

fx = library("fx_pitch.lib");
oct1 = hslider("[11]Octave 1[style:knob][unit:%][tooltip:Level one octave down]", 70, 0, 100, 1) * 0.01;
oct2 = hslider("[12]Octave 2[style:knob][unit:%][tooltip:Level two octaves down]", 25, 0, 100, 1) * 0.01;
dry = hslider("[13]Direct[style:knob][unit:%][tooltip:Level of the direct sound]", 80, 0, 100, 1) * 0.01;
tone = hslider("[14]Tone[style:knob][unit:Hz][scale:log][tooltip:Treble of the octaves]", 500, 150, 3000, 1);
square = hslider("[15]Shape[style:knob][unit:%][tooltip:The string's waveform to a square wave]", 15, 0, 100, 1) * 0.01;

// flip-flops divide the trigger; multiplied with the low-passed string they give clean octaves
// They wait for the string to cross zero, where turning it over makes no step.
crossing(t, y) = loop ~ _ : \(armed).((armed' > armed) & (t == 0))
with { loop(armed) = select2(t, armed * float((y > 0.0) | (y' <= 0.0)), 1.0); };
flip(t) = loop ~ _ with { loop(q) = select2(t, q, 1.0 - q); };
// "One and two octaves below": turns the wave over at every second swing, which halves its pitch.
oct(x) = (o1 * a1 + o2 * a2) : fx.lp2(tone) : fx.hp1(25) : fx.bound2
with { edge = found : !, _; found = fx.track(x); t1 = crossing(edge, y); q1 = flip(t1);
  // the first octave crosses zero half a wave of the string later
  q2 = flip(crossing(t1 & (q1 > 0.5), 0.0 - y));
  // little more than the fundamental of the note, so that the octaves are nearly round
  per = found : _, !;
  y = x : fx.hp1(30) : fx.lp2(fx.smoms(5, fx.clamp(80.0, 550.0, 1.3 * fx.FS / max(1.0, per)))); e = fx.env(3, 50, y);
  s = fx.smo(square);
  sm(q) = fx.lp1(1800, 2.0 * q - 1.0);
  o1 = 1.8 * fx.mix(y, 0.75 * e, s) * sm(q1); o2 = 2.0 * fx.mix(y * sm(q1), 0.75 * e, s) * sm(q2);
  a1 = fx.smo(1.4 * oct1); a2 = fx.smo(1.4 * oct2); };
process = fx.direct(dry, (oct <: _, _)) : fx.out2(fx.levelK(16));
