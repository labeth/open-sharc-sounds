// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Squash Box";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two-knob pedal compressor around a transconductance amplifier: country snap and endless sustain";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.squash";
declare tags "compressor,pedal,sustain,country";

gl = library("guitar.lib");

sus = hslider("[01]Sustain[style:knob][tooltip:Gain in front of the compression: more is longer and noisier]", 6, 0, 10, 0.1) / 10;
att = hslider("[02]Attack[style:knob][tooltip:Lets more of the pick through when turned up]", 5, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
tone = hslider("[04]Tone[style:knob][tooltip:Restores treble lost while compressing]", 5, 0, 10, 0.1) / 10;
wet = gl.mixKnob(5);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
// The control capacitor charges through the attack pot and discharges slowly: every new note is caught
// again. Full-wave detector on the output of an amplifier with up to 38 dB of gain.
g0 = gl.db(8 + 30 * sus) : gl.lag(gl.tc(0.1)); // slower than the detector: no burst from a fast turn
env(x) = x * g0 : gl.hp1(90) : abs : gl.ar(gl.tc(0.0015 + 0.03 * att * att), gl.tc(0.35));
g(x) = 1 / (1 + 11 * env(x));
comp = gl.db(gl.levelled(sus, 9.8, -6.6, 3.5));
shown(g) = attach(g, gr(gl.meter(g)));
wetpath(x) =
    x * g0 * shown(g(x))
    : gl.upX
    : gl.softlimX(1.2)
    : gl.dnX
    : gl.lo1(1600, 1, 0.75 + 0.5 * tone);
process(x) = (wetpath(x) * comp * wet + x * (1 - wet)) : gl.out(0, level);
