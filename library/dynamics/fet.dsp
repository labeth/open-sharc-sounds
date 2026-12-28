// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "FET Compressor";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Field-effect limiting amplifier: microsecond attack, aggressive, exciting";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.fet";
declare tags "compressor,fast,aggressive,vintage";

gl = library("guitar.lib");

inp = hslider("[01]Input[style:knob][tooltip:Drives the signal into the fixed threshold]", 5, 0, 10, 0.1) / 10;
att = hslider("[02]Attack[style:knob][tooltip:0 is slow (1 ms), 10 is fast (0.03 ms)]", 4, 0, 10, 0.1) / 10;
rel = hslider("[03]Release[style:knob][tooltip:0 is slow (0.9 s), 10 is fast (60 ms)]", 6, 0, 10, 0.1) / 10;
ratio = nentry("[04]Ratio[style:menu{'3':0;'6':1;'10':2;'30':3;'Crush':4}][tooltip:Crush is over-compression with distortion]", 0, 0, 4, 1);
level = gl.levelKnob(5);
wet = gl.mixKnob(6);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
slope = gl.pick(5, ratio, (0.6667, 0.8333, 0.9, 0.9667, 0.98));
th = gl.pick(5, ratio, (-28, -26, -25, -24, -30));
// The slow end of Attack lets the first wave of a pick through, the fast end is one sample and a half. The fast
// end of Release is three periods of the lowest string: anything shorter follows the wave of the note.
ta = 0.001 * exp(-3.5 * att);
tr = 0.9 * exp(-2.7 * rel);
// Reduction in dB from the level of every single sample: with the attack set fast it follows the
// waveform itself in the bass, which is where the grit of these units comes from.
drv = gl.db(30 * inp - 6);
red(u) = gl.reduct(th, slope, 6, gl.todb(abs(u))) : gl.ar(gl.tc(ta), gl.tc(tr));
reduced(r) = attach(gl.fall(r), gr(0 - r));
comp = gl.db(gl.levelled(inp, 14.1, -12.9, 1.7));
colour = gl.upX : gl.asymX(1.3, 1.7) : gl.dnX;
limited(x) = x * drv * reduced(red(x * drv)) : colour;
process(x) = limited(x) * comp * wet + x * (1 - wet) : gl.out(0, level);
