// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Ladder Filter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The four-pole low-pass of a synthesizer with drive, touch and an oscillator.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.ladder_filter";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,synth,lowpass,envelope";

fx = library("fx_tone.lib");
// The ladder and its solution: see fx.ladder.
cut = hslider("[11]Cutoff[style:knob][unit:Hz][scale:log][tooltip:Corner of the filter]", 900, 40, 10000, 1);
res = hslider("[12]Resonance[style:knob][unit:%][tooltip:Peak at the corner, near whistling at the end]", 45, 0, 100, 1) * 0.01;
touch = hslider("[13]Touch[style:knob][unit:oct][tooltip:Picking opens the filter; negative closes it]", 1.5, -5, 5, 0.1);
drive = hslider("[14]Drive[style:knob][unit:dB][tooltip:Level into the ladder]", 6, 0, 30, 0.5);
depth = hslider("[21]Sweep[style:knob][unit:oct][tooltip:Range of the oscillator]", 0, 0, 4, 0.1);
speed = fx.speedK(22, 0.5, 0.05, 15);
sync = fx.syncMenu(23);

g = fx.smo(fx.db(drive));
l = fx.smo(depth) * fx.sinp(fx.beat(fx.syncHz(sync, speed)));
// "Singing filter": takes away the top, and lifts what is just at its limit.
// one ladder, as in the instrument: the filtered sound is mono
wet(x) = x * g : fx.ladder(c, fx.smo(3.85 * res))
  : *(fx.smo((1.0 + 1.6 * res) * fx.db(-0.75 * drive)))
with { c = fx.gtanf(fx.sweep(fx.smo(cut), 1.0, l + fx.smo(touch) * fx.touch(10, 3, 140, x))
  : max(20.0)); };
process = fx.blend1(100, 1.5, (wet <: _, _));
