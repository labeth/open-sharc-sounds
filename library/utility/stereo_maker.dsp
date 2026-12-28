// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-841
declare name "Stereo Maker";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Turns a mono sound into a wide one whose two sides add up to the original again, without delay echo or movement.";
declare helix_class "utility";
declare helix_module "org.openhelix.utility.stereo_maker";
declare tags "utility,stereo,mono,widener";

fx = library("fx_line.lib");
// Complementary pair: the sum passes unchanged, an allpass-smeared copy is added on one side and
// taken off on the other (after M. R. Schroeder, "An artificial stereophonic effect obtained from
// a single signal", JAES 6(2), 1958).
width = hslider("[11]Width[style:knob][unit:%][tooltip:Amount of difference between the sides]", 60, 0, 100, 1) * 0.01;
low = hslider("[12]Bass Mono[style:knob][unit:Hz][scale:log][tooltip:Below this the sound stays in the middle]", 160, 30, 800, 1);
blur = hslider("[13]Blur[style:knob][unit:%][tooltip:Fine or coarse pattern of the difference]", 40, 0, 100, 1) * 0.01;

g = fx.smo(0.35 + 0.3 * blur);
// "Difference of the sides": a smeared copy without its lowest part. One side gets it added, the other gets
// it taken away.
diff = fx.apd(256, 131, g) : fx.apd(512, 293, g) : fx.apd(1024, 577, g) : fx.hp2(low)
  : *(fx.smo(0.9 * width));
process = fx.mono <: _, diff <: +, - : fx.out2(fx.levelK(14) - 1.0);
