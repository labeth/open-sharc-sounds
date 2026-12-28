// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Detune";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two copies, a few cents apart, left and right: width and thickness without a sweep.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.detune";
declare tags "pitch,detune,stereo,doubler";

fx = library("fx_pitch.lib");
cents = hslider("[11]Detune[style:knob][unit:ct][tooltip:Left goes down and right goes up by this much]", 9, 0, 50, 0.1);
delay = hslider("[12]Delay[style:knob][unit:ms][tooltip:Extra delay of the copies]", 8, 0, 40, 0.1);
spread = hslider("[13]Spread[style:knob][unit:%][tooltip:Copies to the sides]", 100, 0, 100, 1) * 0.01;
tone = hslider("[14]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut of the copies]", 10, 1, 16, 0.1) * 1000.0;

// The right copy waits a little less than the left one.
v(s, lag, x) = x : fx.dll(2400, fx.smo(fx.ms2s(delay) * (0.8 - 0.2 * s))) : fx.pshift(lag, fx.semis(s * cents * 0.01))
  : fx.lp2(tone) : *(1.15);
// "Two copies, a little off": one a little higher and one a little lower, left and right.
wet(x) = fx.mix(m, a, s), fx.mix(m, b, s)
  with { lag = fx.splicelag(0, x); a = v(-1, lag, x); b = v(1, lag, x); m = 0.6 * (a + b); s = fx.smo(spread); };
process = fx.lifted1(45, 1.0, 1.9, wet);
