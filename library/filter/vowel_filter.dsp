// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Vowel Filter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Three formants shape the sound into vowels; the position can be held, moved by an oscillator or opened by picking.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.vowel_filter";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,vowel,talk,formant";

fx = library("fx_tone.lib");
vowel = hslider("[11]Vowel[style:knob][unit:%][tooltip:From oo over ah to ee; for an expression pedal]", 40, 0, 100, 0.1) * 0.01;
sing = hslider("[12]Clarity[style:knob][unit:%][tooltip:Narrow or wide formants]", 60, 0, 100, 1) * 0.01;
touch = hslider("[13]Touch[style:knob][unit:%][tooltip:Picking moves the vowel; negative goes back]", 40, -100, 100, 1) * 0.01;
move = hslider("[14]Move[style:knob][unit:%][tooltip:An oscillator moves the vowel]", 0, 0, 100, 1) * 0.01;
speed = fx.speedK(21, 0.8, 0.05, 10);
sync = fx.syncMenu(22);

l = fx.sinp(fx.beat(fx.syncHz(sync, speed))) * fx.smo(0.5 * move);
pos(x) = fx.clamp(0.0, 1.0, fx.smo(vowel) + l + fx.smo(touch) * fx.touch(12, 5, 160, x));
wet(x) = fx.vowels(pos(x), fx.smo(0.25 * pow(0.3, sing)), x) + 0.08 * x : *(1.5) : fx.bound2
  <: _, _;
process = fx.blend1(100, -0.5, fx.evened1(2.0, wet));
