// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Pitch Vibrato";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "True pitch vibrato without dry sound, in cents; it can fade in on each note like a singer's.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.pitch_vibrato";
declare tags "vibrato,pitch,expression";

fx = library("fx_line.lib");
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:Vibrato rate]", 5.2, 1, 10, 0.01);
depth = hslider("[12]Depth[style:knob][unit:ct][tooltip:Peak pitch change in cents; less of it on notes that last longer than two seconds]", 22, 0, 100, 1);
onset = hslider("[13]Rise[style:knob][unit:ms][tooltip:Fades in after each new note; 0 is always on]", 0, 0, 2000, 10);
wave = hslider("[14]Shape[style:knob][unit:%][tooltip:Sine to triangle]", 0, 0, 100, 1) * 0.01;
tone = hslider("[15]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut]", 14, 1, 16, 0.1) * 1000.0;
sync = fx.syncMenu(21);

hz = max(0.08, fx.syncHz(sync, speed)); ph = fx.beat(hz);
// peak deviation of a sine sweep of amplitude A samples at f: 2 pi f A / FS; of a triangle 4 f A / FS. The line sways
// by 38 ms at most, for the sound is late by half of that: enough for 100 cents down to half a cycle a second.
amp = min(900.0, depth * 0.00057779 * fx.FS / (2.0 * fx.PI * hz * (1.0 - 0.36338 * wave)));
rise = fx.swell(max(10.0, onset), 0) : \(v).(select2(onset > 0, 1.0, v));
mod(x) = fx.smo(amp) * rise(x) * (1.0 + fx.mix(fx.sinp(ph), fx.trip(ph), fx.smo(wave)))
  : fx.lp1(40);
process(x, y) = a, b with { m = mod(x + y); a = x : fx.dlc(2048, 2.0 + m) : fx.lp2(tone);
  b = y : fx.dlc(2048, 2.0 + m) : fx.lp2(tone); };
