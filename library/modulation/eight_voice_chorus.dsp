// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Eight Voice Chorus";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Eight taps on one line, each with its own rate and place in the stereo field. Sync sets the average rate; the voices do not keep to the beat.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.eight_voice_chorus";
declare tags "chorus,lush,stereo,sync";

fx = library("fx_line.lib");
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:Average sweep rate of the voices]", 0.45, 0.05, 4, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Detune of the voices]", 50, 0, 100, 1) * 0.01;
tone = fx.toneK(13, 9);
width = hslider("[14]Width[style:knob][unit:%][tooltip:Stereo spread of the voices]", 100, 0, 100, 1) * 0.01;
size = hslider("[21]Size[style:knob][unit:%][tooltip:Time between the voices]", 50, 0, 100, 1) * 0.01;

sync = fx.syncMenu(22);
hz = fx.syncHz(sync, speed);
amp = fx.smo(depth * min(2.2, 1.1 / hz));
sz = fx.smo(size);
rate(i) = hz * (0.72 + 0.083 * i);
tap(i, x) = x : fx.dll(1024,
  fx.ms2s(3.0 + sz * 1.55 * i + amp * (1.0 + fx.sinp(fx.phasor(rate(i)) : fx.shift(i * 0.125)))));
pan(i) = width * (0.25 + 0.1 * i) * (1 - 2 * (i % 2));          // alternating sides, wider with i
voice(i) = tap(i) : *(0.42) <: *(1.0 + pan(i)), *(1.0 - pan(i));
// "Eight swaying copies": eight copies whose pitches sway, each in its own way.
wet = _ <: par(i, 8, voice(i)) :> _, _;
process = fx.blend1(55, 1.0, (fx.lp2(tone) : wet));
