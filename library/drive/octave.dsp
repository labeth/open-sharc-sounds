// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Octave Fuzz";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Fuzz into a transformer and full-wave rectifier: a ringing octave above, strongest high on the neck";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.octave";
declare tags "fuzz,octave,psychedelic";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Fuzz[style:knob][tooltip:Gain into the clipping stage]", 7, 0, 10, 0.1) / 10;
oct = hslider("[02]Octave[style:knob][tooltip:From plain fuzz to full octave up]", 8, 0, 10, 0.1) / 10;
tone = gl.toneKnob(3, 5.5);
level = gl.levelKnob(4);

// "First distortion": makes the sound much stronger and presses its tops.
// The first stage only rounds the peaks: a square wave would leave the rectifier as a constant. The slope
// takes the harmonics of the string down, which would hide the octave.
s1 = gl.hpX(70) : gl.lpX(110) : gl.lpX(200) : gl.gainX(22) : gl.asymX(1.4, 1.8);
// "Fold it up": turns the lower half of the wave over and mixes it in: an octave higher.
// Two diodes on a centre-tapped transformer fold the wave: |x|, whose fundamental is the octave.
fold = gl.wiresX <: (up, straight) : gl.addX with {
    up = gl.absX : gl.hpX(25) : gl.gainX(oct * 1.8);
    straight = gl.meanX : gl.gainX(1 - oct);
};
comp = gl.levelled(drive, -9.2, -13.2, 5.7);
process =
    gl.upX
    : s1
    : fold
    : gl.gainX(2 + 60 * gl.taper(drive))
    : gl.softlimX(0.6)
    : gl.dnX
    : gl.lp1(gl.span(1200, 11000, tone))
    : gl.out(comp, level);
