// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Valve Compressor";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Remote cut-off valves: the ratio grows with the level, soft and thick, for glue";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.valvecomp";
declare tags "compressor,tube,vintage,glue";

gl = library("guitar.lib");

inp = hslider("[01]Input[style:knob][tooltip:Level into the valves]", 5, 0, 10, 0.1) / 10;
th = hslider("[02]Threshold[style:knob][tooltip:Sensitivity of the control circuit]", 5, 0, 10, 0.1) / 10;
time = nentry("[03]Time[style:menu{'Fast':0;'Quick':1;'Medium':2;'Slow':3;'Program':4}][tooltip:Attack and release pairs]", 2, 0, 4, 1);
level = gl.levelKnob(4);
wet = gl.mixKnob(5);
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
ta = gl.pick(5, time, (0.0004, 0.002, 0.006, 0.02, 0.004));
tr = gl.pick(5, time, (0.1, 0.25, 0.6, 1.5, 0.4));
drv = gl.db(24 * inp - 4);
// Gain of a remote cut-off pentode falls smoothly with the control voltage: 1 / (1 + v)^2. The control
// circuit measures the output, so a louder input always comes out louder: about 3 dB in for 1 dB out at the
// end, however hard it is driven.
v(y) = y : gl.lp1(9000) : abs : gl.ar(gl.tc(ta), gl.tc(tr)) : *(0.4 + 14 * th * th);
cut(x) = loop ~ _ : (!, _, _) with {
    loop(y) = z, z, g with {
        g = 1 / gl.sq(1 + 0.5 * v(y));
        z = x * g;
    };
};
comp = gl.db(gl.levelled(inp, 9.7, -18.1, 3.0));
valves = gl.upX : gl.asymX(1.6, 2.2) : gl.dnX : gl.trafo(16, 0.2);
shown(y, g) = attach(y, gr(gl.meter(g)));
process(x) = ((x * drv : cut : shown : valves) * comp * wet + x * (1 - wet)) : gl.out(0, level);
