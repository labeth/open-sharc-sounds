// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Gated Fuzz";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Voltage-starved fuzz: splats, zips and stops dead between notes";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.gated";
declare tags "fuzz,gated,synth like";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Fuzz[style:knob][tooltip:Gain into the clipping stage]", 7, 0, 10, 0.1) / 10;
gatek = hslider("[02]Gate[style:knob][tooltip:Bias starvation: how loud a note must be to get through]", 5, 0, 10, 0.1) / 10;
comp0 = hslider("[03]Squash[style:knob][tooltip:Compression of the clipped wave: high values approach a square wave]", 6, 0, 10, 0.1) / 10;
tone = gl.toneKnob(4, 6);
level = gl.levelKnob(5);

// Levels are in widths of the dead zone. The bass goes and the gain comes before the sample rate goes up, where
// they cost a quarter.
wide = 0.035 + 0.575 * gatek;
// "Gain": takes the lowest bass away and makes the sound much stronger. The gain is set here.
pre = gl.hp1(60) : *((10 + 160 * gl.taper(drive)) / wide);
// "First distortion": presses the tops of the wave, one side more than the other.
s1 = gl.asymX(0.6 / wide, 1.1 / wide) : gl.lpX(9000);
// A dead zone that is flatter than gl.crossX: x * (1 - 2.5 / r^3 + 1.5 / r^5), r = sqrt(1 + x^2), which starts with
// the fifth power of x. With the third a note fades out under it, and does not stop.
zone = gl.adaa(2, of, mean) with {
    of(x) = x, sqrt(1 + x * x) - 1;
    mean(a, qa, b, qb) = (a + b) * (0.5 - (2.5 * p * p - 0.5 * (s * s - p)) / (p * p * p * s)) with {
        s = 2 + qa + qb;
        p = (1 + qa) * (1 + qb);
    };
};
// "Second distortion": swallows what is quiet and presses what is loud, so that notes splutter as they fade.
// The zone cuts edges into the wave; without the loss of treble behind it they fold in the last stage.
s2 = zone : gl.lpX(9000) : gl.gainX(wide * (2 + 14 * comp0) / 0.6) : gl.softX;
comp = gl.levelled(drive, -17.54, -6.2, 2.2);
process = pre : gl.upX : s1 : s2 : gl.dnX : gl.lp1(gl.span(1000, 12000, tone)) : gl.out(comp, level);
