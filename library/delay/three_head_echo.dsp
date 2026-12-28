// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Three Head Echo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "One tape past three playback heads, 1 : 2 : 3 apart, in seven combinations: galloping and swinging repeats.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.three_head_echo";
declare tags "delay,tape,multi-head,vintage";

fx = library("fx_line.lib");
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Time to the first head]", 170, 40, 660, 1);
fb = hslider("[12]Feedback[style:knob][unit:%][tooltip:Number of repeats]", 40, 0, 95, 1) * 0.01;
heads = nentry("[13]Heads[style:menu{'1':1;'2':2;'3':4;'1+2':3;'2+3':6;'1+3':5;'All':7}][tooltip:Playback heads in use]", 5, 1, 7, 1) : int;
wow = hslider("[14]Wow Flutter[style:knob][unit:%][tooltip:Uneven tape speed]", 30, 0, 100, 1) * 0.01;
tone = hslider("[21]Tone[style:knob][unit:kHz][scale:log][tooltip:Treble of the repeats]", 4.5, 1, 12, 0.1) * 1000.0;
drive = hslider("[22]Drive[style:knob][unit:%][tooltip:Record level]", 35, 0, 100, 1) * 0.01;
spread = hslider("[23]Spread[style:knob][unit:%][tooltip:Heads 1 and 3 to the sides]", 50, 0, 100, 1) * 0.01;
sync = fx.syncMenu(24);

d = fx.motor(110, 3.0 * float(fx.whole(fx.ms2s(fx.syncMs(sync, time, 660.0))))) / 3.0;   // limited at the last head
w = fx.smo(wow); v = w * w * 30.0 * fx.rndlfo(7, 1.2) + w * 2.4 * fx.sinp(fx.phasor(6.7));
on(k) = fx.smo(float((heads >> k) & 1));
n = float((heads & 1) + ((heads >> 1) & 1) + ((heads >> 2) & 1));
tap(k, x) = x : fx.dls(fx.LINE, max(100.0, (d + v) * (k + 1.0))) : *(on(k));
loop(x, y) = (x + y * fx.smo(fb / max(1.0, n)) : fx.record(drive) : fx.lp2(tone) : fx.hp1(70))
  <: tap(0), tap(1), tap(2);
// "Three echoes": up to three echoes, as from three heads along one tape. Those that are on go in again.
wet(x) = x : (\(y, x).(loop(x, y)) ~ (+ , _ : +))
  : \(a, b, c).(a * (1.0 + s) + b + c * (1.0 - s), a * (1.0 - s) + b + c * (1.0 + s))
  with { s = fx.smo(spread); };
process = fx.insert1(28, -2.0, (wet : *(0.7), *(0.7)));
