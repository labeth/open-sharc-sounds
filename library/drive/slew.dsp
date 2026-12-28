// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Slew Distortion";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Hard-clipping distortion whose slow op-amp turns the treble into a growl as the gain rises";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.slew";
declare tags "distortion,fuzz,versatile";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Distortion[style:knob][tooltip:Gain into the clipping stage]", 5, 0, 10, 0.1) / 10;
filt = hslider("[02]Filter[style:knob][tooltip:Treble cut: clockwise is darker]", 4, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
clipm = nentry("[04]Diodes[style:menu{'Silicon':0;'Light':1;'Uneven':2}][tooltip:Silicon is compressed, Light is louder and open, Uneven adds even harmonics]", 0, 0, 2, 1);

// The gain-bandwidth product of the op-amp is about 1 MHz: at a gain of 1000 nothing above 1 kHz is
// amplified fully. Two gain legs (560 ohm with 2.2 uF... 47 ohm with 4.7 uF) give the upper lift.
g = 12 * exp(4.9 * drive);
lim = gl.pick(3, clipm, (0.55, 1.4, 0.5));
// "Distortion": presses the tops of the wave and then cuts them off.
clip = gl.asymX(lim, lim * (1 + 0.8 * (clipm == 2))) : gl.hardlimX(lim * 0.8);
comp = gl.levelled(drive, -8.8, -22.3, 12.0);
process =
    gl.hp1(20)
    : gl.upX
    : gl.loX(1100, 0.22, 1)
    : gl.gainX(g * 0.35)
    : gl.lpX(gl.clamp(900, 20000, 1.6e6 / g))
    : clip
    : gl.dnX
    : gl.lp1(gl.span(20000, 480, filt))
    : *(1 / lim)
    : gl.out(comp, level);
