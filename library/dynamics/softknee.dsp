// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Studio Compressor";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Clean compressor with a soft knee, automatic make-up gain, side-chain filter and parallel mix";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.softknee";
declare tags "compressor,studio,clean,parallel";

gl = library("guitar.lib");

th = hslider("[01]Threshold[style:knob][unit:dB][tooltip:Level above which the gain is reduced]", -30, -60, 0, 0.5);
ratio = hslider("[02]Ratio[style:knob][unit::1][scale:log][tooltip:How strongly]", 4, 1, 20, 0.1);
att = hslider("[03]Attack[style:knob][unit:ms][scale:log][tooltip:Time until the gain is reduced: longer keeps the pick attack]", 10, 0.1, 100, 0.1);
rel = hslider("[04]Release[style:knob][unit:ms][scale:log][tooltip:Time until the gain has returned]", 120, 10, 1500, 1);
mk = hslider("[05]Make-Up[style:knob][tooltip:Automatic make-up gain: 10 restores the full level lost at -10 dB]", 7, 0, 10, 0.1) / 10;
wet = gl.mixKnob(6);
knee = hslider("[07]Knee[style:knob][unit:dB][tooltip:Width of the bend around the threshold]", 8, 0, 24, 0.5);
sc = hslider("[08]SC Low Cut[style:knob][unit:Hz][scale:log][tooltip:Keeps bass out of the detector]", 80, 20, 500, 1);
level = gl.levelKnob(9);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
slope = 1 - 1 / ratio;
// Peak detector in the log domain, then attack and release on the reduction itself (Giannoulis,
// Massberg, Reiss, "Digital dynamic range compressor design", JAES 60(6), 2012).
red(x) =
    x
    : gl.hp1(sc)
    : abs
    : gl.ar(1, gl.tc(0.01))
    : gl.todb
    : gl.reduct(th, slope, knee)
    : gl.ar(gl.tc(att * 0.001), gl.tc(rel * 0.001));
// The make-up comes later than the reduction and goes before it, so that a turned control makes no burst.
makeup = mk * slope * max(0, -10 - th) : gl.ar(gl.tc(0.02 + 0.0015 * att), gl.tc(0.005));
reduced(r) = attach(gl.fall(r), gr(0 - r));
// "Press the peaks": how much of the sound is let through, mixed with the untouched sound.
pressed(x) = wet * gl.db(makeup) * reduced(red(x)) + 1 - wet;
process(x) = x * pressed(x) * gl.db(level);
