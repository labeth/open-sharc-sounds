// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Capo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Puts the whole guitar in another tuning: down to an octave below or up like a capo, with the direct sound gone. A light shifter for notes and small moves; whole chords are cleaner in the Chord Shifter.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.capo";
declare tags "pitch,transpose,tuning,poly";

fx = library("fx_pitch.lib");
track = fx.trackK;
st = hslider("[11]Shift[style:knob][unit:st][tooltip:Semitones up or down]", -2, -12, 12, 1);
fine = hslider("[12]Fine[style:knob][unit:ct][tooltip:Fine tuning]", 0, -50, 50, 1);
bright = hslider("[13]Bright[style:knob][unit:dB][tooltip:Makes up for the treble that a shift moves]", 0, -6, 9, 0.1);

total = st + 0.01 * fine;
off = fx.smoms(15, float(abs(total) < 0.005));
// "Move the pitch": plays the sound higher or lower, by half tones and a fine step.
sh(x) = fx.mix(fx.pshift(fx.splicelag(track, x), fx.semis(total), x), x, off);
process = fx.mono : sh : fx.lo1(2200, 1.0, fx.smo(fx.db(bright))) <: _, _ : fx.out2(fx.levelK(14));
