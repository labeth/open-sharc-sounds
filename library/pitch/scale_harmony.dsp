// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Scale Harmony";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Adds one or two voices in a key to a single-note line: a third, a fifth or any other step of the scale.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.scale_harmony";
declare tags "pitch,harmony,scale,mono";

fx = library("fx_pitch.lib");
key = nentry("[11]Key[style:menu{'C':0;'C#':1;'D':2;'D#':3;'E':4;'F':5;'F#':6;'G':7;'G#':8;'A':9;'A#':10;'B':11}][tooltip:Root of the scale]", 9, 0, 11, 1) : int;
scale = nentry("[12]Scale[style:menu{'Major':0;'Minor':1;'Dorian':2;'Mixolydian':3;'Harm Minor':4;'Phrygian':5;'Lydian':6}][tooltip:Notes the voices may use]", 1, 0, 6, 1) : int;
v1 = nentry("[13]Voice 1[style:menu{'Oct down':-7;'6th down':-5;'5th down':-4;'4th down':-3;'3rd down':-2;'Unison':0;'3rd up':2;'4th up':3;'5th up':4;'6th up':5;'Oct up':7}][tooltip:Scale steps from your note]", 2, -7, 7, 1) : int;
v2 = nentry("[14]Voice 2[style:menu{'Oct down':-7;'6th down':-5;'5th down':-4;'4th down':-3;'3rd down':-2;'Unison':0;'3rd up':2;'4th up':3;'5th up':4;'6th up':5;'Oct up':7}][tooltip:Scale steps from your note]", 4, -7, 7, 1) : int;
l1 = hslider("[15]Level 1[style:knob][unit:%][tooltip:Level of voice 1]", 70, 0, 100, 1) * 0.01;
l2 = hslider("[16]Level 2[style:knob][unit:%][tooltip:Level of voice 2]", 0, 0, 100, 1) * 0.01;
gl = hslider("[21]Glide[style:knob][unit:ms][tooltip:Voices slide to the next note]", 12, 1, 200, 1);
spread = hslider("[22]Spread[style:knob][unit:%][tooltip:Voices to the sides]", 40, 0, 100, 1) * 0.01;
dry = hslider("[23]Direct[style:knob][unit:%][tooltip:Level of your note]", 85, 0, 100, 1) * 0.01;

// seven steps of each scale in semitones
steps = waveform{0,2,4,5,7,9,11, 0,2,3,5,7,8,10, 0,2,3,5,7,9,10, 0,2,4,5,7,9,10, 0,2,3,5,7,8,11,
  0,1,3,5,7,8,10, 0,2,4,6,7,9,11};
at(k) = steps, int(max(0, min(48, k))) : rdtable;
sem(d) = at(scale * 7 + d);                                     // 0 <= d < 7
// scale step at or below a pitch class; notes between two steps move with the lower one
deg(pc) = sum(i, 6, pc >= sem(i + 1));
shiftof(note, v) = float(sem(t % 7) + 12 * (t / 7 : int) - 12 - sem(d))
  with { pc = (note - key + 120) % 12; d = deg(pc); t = d + v + 7; };
// nearest semitone; it changes only when the pitch has left the old one by 0.65 of a step
note(per) = loop ~ _ : int
  with { m = 69.0 + 17.3123405 * log(109.0909 / max(20.0, per));
  loop(n) = select2(abs(m - n) > 0.65, n, floor(m + 0.5)); };
// "Second voices": listens for your note and adds others that fit the scale.
wet(x) = fx.spread2(fx.smo(spread), a, b)
with { per = fx.track(x) : _, !; n = note(per); l = fx.splicelagn(4, 0, x);
  ratio(v) = fx.xp2(fx.smoms(gl, shiftof(n, v)) / 12.0);
  a = fx.pshift(l, ratio(v1), x) * fx.smo(l1 * 0.9);
    b = fx.pshift(l, ratio(v2), x) * fx.smo(l2 * 0.9); };
process = fx.direct(dry, wet) : fx.out2(fx.levelK(24) - 0.5);
