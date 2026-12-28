// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Hollow Fuzz";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Wild fuzz with octave from a transistor phase splitter and a switchable one-kilohertz hollow";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.hollow";
declare tags "fuzz,octave,stoner,wild";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Fuzz[style:knob][tooltip:Gain into the clipping behind the octave section]", 8, 0, 10, 0.1) / 10;
oct = hslider("[02]Octave[style:knob][tooltip:Balance of the two rectifier halves: 10 is a pure octave]", 8, 0, 10, 0.1) / 10;
mode = nentry("[03]Tone[style:menu{'Hollow':0;'Full':1}][tooltip:Hollow has a deep cut at 1 kHz, where the octave of high notes is]", 1, 0, 1, 1);
level = gl.levelKnob(4);

// "First distortion": makes the sound much stronger and presses its tops.
// The wave must still be round when it is folded: the absolute value of a square wave is constant. So most
// of the gain comes after the rectifier. And only a wave without a second harmonic of its own folds into a
// clear octave: the two slopes in front take the harmonics of the string down by 12 dB per octave.
s1 = gl.hpX(50) : gl.lpX(100) : gl.lpX(100) : gl.gainX(24) : gl.softlimX(2);
// "Fold it up": turns the lower half of the wave over and mixes it in: an octave higher.
fold = gl.wiresX <: (up, straight) : gl.addX with {
    up = gl.absX : gl.hpX(30) : gl.gainX(0.4 + oct * 1.2);
    straight = gl.meanX : gl.gainX(1 - oct);
};
// "Two voices": one of two tones: with a hollow middle, or only a little darker.
voice(x) = select2(mode, gl.bell(1000, 0.55, 0.07, x) * 1.7, gl.lp1(4200, x));
comp = gl.levelled(drive, -6.8, -10.1, 4.6);
process =
    gl.upX
    : s1
    : fold
    : gl.gainX(3 + 90 * gl.taper(drive))
    : gl.lpX(6500)
    : gl.softlimX(0.35)
    : gl.dnX
    : voice
    : gl.out(comp, level);
