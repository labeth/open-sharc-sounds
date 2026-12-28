// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Optical Compressor";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Light-dependent resistor leveller: slow, program dependent, almost invisible";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.opto";
declare tags "compressor,optical,vintage,smooth";

gl = library("guitar.lib");

red0 = hslider("[01]Reduction[style:knob][tooltip:Brightness of the lamp: how much is levelled]", 5, 0, 10, 0.1) / 10;
level = hslider("[02]Gain[style:knob][unit:dB][tooltip:Output gain on top of the automatic compensation]", 0, -24, 24, 0.5);
mode = nentry("[03]Mode[style:menu{'Compress':0;'Limit':1}][tooltip:Limit is steeper]", 0, 0, 1, 1);
emph = hslider("[04]Emphasis[style:knob][tooltip:Makes the lamp react more to treble]", 2, 0, 10, 0.1) / 10;
warm = hslider("[05]Warmth[style:knob][tooltip:Valve stage after the resistor]", 3, 0, 10, 0.1) / 10;
gr(x) = attach(x, x : hbargraph("[90]Gain Red.[unit:dB]", -30, 0));
// The cell recovers in two parts: half in about 60 ms, the rest over seconds, slower the longer and
// harder it was lit.
drv = gl.db(-14 + 44 * red0);
cell(x) = fast + slow with {
    e = x * drv : gl.lo1(1000, 1 - 0.8 * emph, 1 + emph) : abs : gl.ar(gl.tc(0.01), gl.tc(0.06));
    i = max(0, e - 0.08);
    fast = 0.6 * i : gl.ar(gl.tc(0.008), gl.tc(0.05));
    slow = loop ~ _ with { loop(s) = s + select2(0.6 * i > s, gl.tc(1.8), gl.tc(0.18)) * (0.6 * i - s); };
};
g(x) = 1 / (1 + (2.2 + 5 * mode) * cell(x));
comp = gl.db(gl.levelled(red0, 2.1, 0.3, 23.2));
valve =
    gl.upX
    : gl.gainX(1 + 3 * warm)
    : gl.asymX(1.4, 2.4)
    : gl.gainX(1 / (1 + 2.7 * warm))
    : gl.dnX;
shown(g) = attach(g, gr(gl.meter(g)));
process(x) = x * shown(g(x)) * comp : valve : gl.out(0, level);
