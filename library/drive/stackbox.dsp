// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Stack Distortion";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Op-amp distortion through a full treble-middle-bass network: an amplifier stack in a box";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.stackbox";
declare tags "distortion,crunch";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Gain[style:knob][tooltip:Gain into the clipping stage]", 5, 0, 10, 0.1) / 10;
bass = hslider("[02]Bass[style:knob][tooltip:Bass of the passive tone network]", 5, 0, 10, 0.1) / 10;
mid = hslider("[03]Middle[style:knob][tooltip:Middle of the passive tone network]", 6, 0, 10, 0.1) / 10;
treb = hslider("[04]Treble[style:knob][tooltip:Treble of the passive tone network]", 6, 0, 10, 0.1) / 10;
level = gl.levelKnob(5);

// "First distortion": makes the sound much stronger and presses its tops. The gain is set here.
s1 = gl.hpX(80) : gl.gainX(3 + 120 * gl.taper(drive)) : gl.lpX(8000) : gl.asymX(1.1, 1.8);
// "Second distortion": makes the sound much stronger and presses its tops.
s2 = gl.gainX(1.6) : gl.softlimX(0.8);
comp = gl.levelled(drive, -14.1, -18.2, 7.6);
process =
    gl.lo1(300, 0.6, 1)
    : gl.upX
    : s1
    : s2
    : gl.stackCrunch(treb, mid, bass)
    : gl.dnX
    : gl.lp1(9000)
    : gl.out(comp + 12.04, level);
