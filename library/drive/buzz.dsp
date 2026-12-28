// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Buzz Distortion";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Heavy clipping between two resonant peaks, at 90 Hz and 1 kHz: a wall of buzz";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.buzz";
declare tags "distortion,metal,buzz,high gain";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Distortion[style:knob][tooltip:Gain into the clipping stage]", 8, 0, 10, 0.1) / 10;
low = hslider("[02]Low[style:knob][tooltip:Resonance at 90 Hz]", 8, 0, 10, 0.1) / 10;
high = hslider("[03]High[style:knob][tooltip:Twin resonance at 1 and 1.4 kHz]", 8, 0, 10, 0.1) / 10;
level = gl.levelKnob(4);
tight = hslider("[05]Tight[style:knob][tooltip:Bass cut before the clipping]", 3, 0, 10, 0.1) / 10;

// "First distortion": makes the sound much stronger and presses its tops. The gain is set here.
s1 =
    gl.hpX(60 + 300 * tight)
    : gl.gainX(8 + 200 * gl.taper(drive))
    : gl.asymX(0.5, 0.75)
    : gl.lpX(6500)
    : gl.hpX(60);
// "Second distortion": makes the sound much stronger and presses its tops.
s2 = gl.gainX(7) : gl.softlimX(0.45);
b(x) = gl.db(24 * x - 8);
// "Tone controls": bass, middle and treble, each with a range of its own.
eq =
    gl.bell(87, 1.6, b(low))
    : gl.bell(960, 1.4, b(high))
    : gl.bell(1380, 1.6, gl.db(12 * high - 4))
    : gl.lpq(5600, 0.9);
comp = gl.levelled(drive, -21.6, -2.7, 1.4);
process = gl.upX : s1 : s2 : gl.dnX : eq : gl.out(comp, level);
