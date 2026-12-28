// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Two-Band Bass Compressor";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Separate compression of lows and highs, so a low string no longer ducks the slap";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.bass2band";
declare tags "compressor,bass,multiband";

gl = library("guitar.lib");

xo = hslider("[01]Crossover[style:knob][unit:Hz][scale:log][tooltip:Split between the bands]", 220, 80, 900, 1);
lo0 = hslider("[02]Low Amount[style:knob][tooltip:Compression of the lows]", 6, 0, 10, 0.1) / 10;
hi0 = hslider("[03]High Amount[style:knob][tooltip:Compression of the highs]", 4, 0, 10, 0.1) / 10;
bal = hslider("[04]Balance[style:knob][unit:dB][tooltip:Positive raises the highs against the lows]", 0, -12, 12, 0.5);
rel = hslider("[05]Release[style:knob][unit:ms][scale:log][tooltip:Release of both bands]", 150, 30, 1000, 1);
level = gl.levelKnob(6);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
band(a, ta, x) = x * gl.db(a * 17) * gl.fall(r), r with {
    r = abs(x) : gl.ar(1, gl.tc(0.02)) : gl.todb : gl.reduct(-20 - 24 * a, 0.72, 10)
        : gl.ar(gl.tc(ta), gl.tc(rel * 0.001));
};
// First order split: the bands add up to the input exactly.
process(x) = ((band(lo0, 0.012, l), band(hi0, 0.004, x - l)) : join) * gl.db(level) with {
    l = gl.lp1(xo, x);
    join(a, ra, b, rb) = attach(a * gl.db(0 - bal / 2) + b * gl.db(bal / 2), gr(0 - max(ra, rb)));
};
