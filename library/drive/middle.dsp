// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Middle Drive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Midrange overdrive: soft clipping in the feedback path of an op-amp, with the clean signal always present";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.middle";
declare tags "overdrive,mid boost,blues,tightener";

gl = library("guitar.lib");

drive = gl.driveKnob(1, 5);
tone = gl.toneKnob(2, 5);
level = gl.levelKnob(3);
low = hslider("[04]Low End[style:knob][tooltip:Bass that reaches the clipping stage; 0 is the tight classic voice]", 2, 0, 10, 0.1) / 10;

// Diodes across the feedback resistor (51k + 500k pot, 51 pF) limit only the amplified part: the
// input itself is added unclipped. The gain leg (4.7k, 47 nF) starts at 720 Hz.
rf = 51 + 500 * gl.taper(drive);
clipped = gl.gainX(rf / 4.7) : gl.hpX(720 - 560 * low) : gl.lpX(3.12e6 / rf) : gl.softlimX(0.55);
// "Rough beside clean": adds a pressed copy to the clean sound, so that the notes stay clear.
stage = gl.wiresX <: (clipped, gl.wiresX) : gl.addX;
// "Tone": sets how much of the top is left.
// 1k and 220 nF, then an active treble control around the same corner.
voice = gl.lo1(723, 1, 0.1 + 1.1 * tone * tone) : gl.lp1(7000);
comp = gl.levelled(drive, -7.2, -3.9, -1.3);
process = gl.upX : stage : gl.dnX : voice : gl.out(comp, level);
