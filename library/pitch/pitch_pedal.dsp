// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Pitch Pedal";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Bends everything between two intervals with a pedal, or jumps there while a switch is held. A light shifter for notes and small moves; whole chords are cleaner in the Chord Shifter.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.pitch_pedal";
declare tags "pitch,pedal,bend,expression";

fx = library("fx_pitch.lib");
track = fx.trackK;
pedal = hslider("[11]Pedal[style:knob][unit:%][tooltip:Expression pedal: from Heel to Toe]", 0, 0, 100, 0.1) * 0.01;
toe = hslider("[12]Toe[style:knob][unit:st][tooltip:Interval with the pedal down]", 12, -24, 24, 1);
heel = hslider("[13]Heel[style:knob][unit:st][tooltip:Interval with the pedal up]", 0, -24, 24, 1);
gl = hslider("[14]Glide[style:knob][unit:ms][scale:log][tooltip:Time to reach the interval]", 40, 5, 1500, 1);
kick = button("[21]Jump[tooltip:Goes to Toe while held]");
tone = hslider("[22]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut of the shifted sound]", 12, 2, 16, 0.1) * 1000.0;

st = fx.mix(heel, toe, max(pedal, float(kick))) : fx.smoms(gl);
sh(l, x) = fx.pshift(l, fx.xp2(st / 12.0), x) : fx.lp2(tone);
// close to zero shift the plain sound takes over, so a resting pedal is free of any side effect
flat = fx.smoms(20, float(abs(st) < 0.03));
// "Bend the pitch": moves the pitch up or down as far as the pedal says.
wet(x) = fx.mix(sh(fx.splicelag(track, x), x), x, flat) <: _, _;
process = fx.blend1(100, 0, wet);
