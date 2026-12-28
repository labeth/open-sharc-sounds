// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Octave Stack";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Octaves stacked over and under a line: one up, one down and two down. A light shifter for single notes: for whole chords take the Chord Shifter.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.octave_stack";
declare tags "pitch,octave,bass,organ";

fx = library("fx_pitch.lib");
track = fx.trackK;
up = hslider("[11]Up[style:knob][unit:%][tooltip:Level one octave up]", 45, 0, 100, 1) * 0.01;
dn = hslider("[12]Down[style:knob][unit:%][tooltip:Level one octave down]", 55, 0, 100, 1) * 0.01;
dn2 = hslider("[13]Down 2[style:knob][unit:%][tooltip:Level two octaves down]", 0, 0, 100, 1) * 0.01;
dry = hslider("[14]Direct[style:knob][unit:%][tooltip:Level of the direct sound]", 80, 0, 100, 1) * 0.01;
tone = hslider("[15]Tone[style:knob][unit:kHz][scale:log][tooltip:Treble of the octaves]", 5, 0.5, 12, 0.1) * 1000.0;

// "Octaves": the same notes an octave higher, one lower and two lower.
oct(x) = fx.pshift(l, 2.0, x) * fx.smo(up) + fx.pshift(l, 0.5, x) * fx.smo(1.1 * dn)
  + fx.pshift(l, 0.25, x) * fx.smo(1.2 * dn2) : fx.lp2(tone) with { l = fx.splicelag(track, x); };
process = fx.direct(dry, (oct <: _, _)) : fx.out2(fx.levelK(16) - 1.9);
