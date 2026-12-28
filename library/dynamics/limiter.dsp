// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Look-Ahead Limiter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Stereo ceiling that no peak passes: 1.3 ms of look-ahead, inaudible until pushed";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.limiter";
declare tags "limiter,stereo,utility,output";
// Two channels share one detector.

gl = library("guitar.lib");

inp = hslider("[01]Drive[style:knob][unit:dB][tooltip:Gain into the limiter]", 0, 0, 24, 0.5);
top = hslider("[02]Ceiling[style:knob][unit:dB][tooltip:Highest output level]", -1, -24, 0, 0.1);
rel = hslider("[03]Release[style:knob][unit:ms][scale:log][tooltip:Recovery after a peak]", 80, 5, 1000, 1);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
c = gl.db(top);
// Maximum over 64 samples, then an average over 64 samples, in six steps each. 63 samples after a peak
// every gain in the average is one that the peak has set: the delayed peak meets it, and the ceiling holds.
maxw = seq(i, 6, _ <: max(_, @(1 << i)));
avgw = seq(i, 6, (_ <: _, @(1 << i) :> _)) : *(1 / 64);
gain(p) = c / max(c, p) : slow : avgw with {
    slow(t) = 1 - (1 - t : gl.ar(1, gl.tc(rel * 0.001)));
};
process(l, r) = (l @ 63) * g, (r @ 63) * g with {
    d = gl.db(inp);
    g = max(abs(l), abs(r)) * d : maxw : gain : show : *(d);
    show(g) = attach(g, gr(gl.meter(g)));
};
