// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Chord Resonator";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Four tuned strings that sing along with whatever goes in: percussion becomes harmony, a guitar gets a sitar's sympathetic strings.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.chord_resonator";
declare tags "filter,resonator,strings,drone,ambient";
// The strings ring on at their own notes beside any tone: that is no aliasing. fx_tone_test.py: it is linear.
declare helix_test "noalias";

fx = library("fx_line.lib");
root = hslider("[11]Root[style:knob][unit:st][tooltip:Semitones above low E (82.4 Hz)]", 5, 0, 24, 1);
chord = nentry("[12]Chord[style:menu{'Fifths':0;'Major':1;'Minor':2;'Sus':3;'Major 7':4;'Minor 7':5;'Octaves':6}][tooltip:Tuning of the four strings]", 0, 0, 6, 1) : int;
decay = hslider("[13]Decay[style:knob][unit:s][scale:log][tooltip:How long the strings ring]", 2.5, 0.2, 12, 0.01);
damp = fx.damp2hz(fx.dampK(14, 29));
spread = hslider("[21]Spread[style:knob][unit:%][tooltip:Strings across the stereo field]", 70, 0, 100, 1) * 0.01;

s2 = (7.0, 4.0, 3.0, 5.0, 4.0, 3.0, 12.0) : fx.sel(7, chord);
s3 = (12.0, 7.0, 7.0, 7.0, 7.0, 7.0, 19.0) : fx.sel(7, chord);
s4 = (19.0, 12.0, 12.0, 12.0, 11.0, 10.0, 24.0) : fx.sel(7, chord);
string(n, st) = fx.resonator(n, 82.4069 * fx.semis(root + st), decay, damp);
// a long decay stores more energy: the input is turned down to match
pre = fx.hp1(90) : *(0.12 * pow(decay, -0.35));
w = fx.smo(spread);
// "Ringing strings": four strings that ring along with what you play.
wet = pre <: string(600, 0.0), string(500, s2 + 0.03), string(500, s3 - 0.02),
  string(500, s4 + 0.04) : \(a, b, c, d).(a + c, b + d) : fx.spread2(w);
process = fx.lifted1(45, -5.0, -3.9, wet);
