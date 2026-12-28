// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Dual Shifter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two voices, each with its own interval, fine tuning and level, spread left and right. A light shifter: single notes come out clean, and Chords keeps a chord in tune with side tones that you hear. The Chord Shifter moves chords cleanly.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.dual_shifter";
declare tags "pitch,shift,stereo,poly";

fx = library("fx_pitch.lib");
track = fx.trackK;
s1 = hslider("[11]Shift 1[style:knob][unit:st][tooltip:Interval of voice 1]", 7, -24, 24, 1);
s2 = hslider("[12]Shift 2[style:knob][unit:st][tooltip:Interval of voice 2]", -12, -24, 24, 1);
l1 = hslider("[13]Level 1[style:knob][unit:%][tooltip:Level of voice 1]", 50, 0, 100, 1) * 0.01;
l2 = hslider("[14]Level 2[style:knob][unit:%][tooltip:Level of voice 2]", 50, 0, 100, 1) * 0.01;
dry = hslider("[15]Direct[style:knob][unit:%][tooltip:Level of the direct sound]", 80, 0, 100, 1) * 0.01;
f1 = hslider("[21]Fine 1[style:knob][unit:ct][tooltip:Fine tuning of voice 1]", 4, -50, 50, 1);
f2 = hslider("[22]Fine 2[style:knob][unit:ct][tooltip:Fine tuning of voice 2]", -4, -50, 50, 1);
spread = hslider("[23]Spread[style:knob][unit:%][tooltip:Voices to the sides]", 60, 0, 100, 1) * 0.01;
tone = hslider("[24]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut of the voices]", 9, 1, 16, 0.1) * 1000.0;

// "Two other pitches": two copies, each with a pitch of its own.
wet(x) = voice(s1 + 0.01 * f1, l1), voice(s2 + 0.01 * f2, l2) : fx.spread2(fx.smo(spread))
with { lag = fx.splicelag(track, x); voice(st, lev) = fx.pshift(lag, fx.semis(st), x) * fx.smo(lev)
  : fx.lp2(tone); };
process = fx.direct(dry, wet) : fx.out2(fx.levelK(16) - 1.4);
