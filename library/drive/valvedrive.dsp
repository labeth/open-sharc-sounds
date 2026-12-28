// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Triode Drive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Overdrive from two real triode stages with their blocking and bias shift, and a two-band EQ";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.valvedrive";
declare tags "overdrive,tube,preamp";

gl = library("guitar.lib");

drive = hslider("[01]Drive[style:knob][tooltip:Gain into the first valve]", 6.5, 0, 10, 0.1) / 10;
bass = hslider("[02]Bass[style:knob][tooltip:Low shelf after the valves]", 5, 0, 10, 0.1) / 10;
treb = hslider("[03]Treble[style:knob][tooltip:High shelf after the valves]", 5, 0, 10, 0.1) / 10;
level = gl.levelKnob(4);
bias = hslider("[05]Bias[style:knob][tooltip:Working point of the second valve: hot at 0, cold and spluttering at 10]", 5, 0, 10, 0.1) / 10;

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
v1 =
    gl.coupleX(20, 0.3)
    : gl.gainX(1 + 22 * gl.taper(drive))
    : gl.triodeX(0.9, 0.45)
    : gl.lpX(9000);
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
// The coupling capacitor of the second valve charges when a hard pick drives the grid positive, and needs
// about 30 ms to recover: the valve is biased off and splutters.
v2 = gl.hpX(45) : gl.coupleX(5, 1) : gl.gainX(3.2) : gl.triodeX(0.4, bias) : gl.lpX(11000);
// "More body": lifts the lower middle and holds back the top.
// The Miller capacitance of the high plate resistors takes the top, and the small coupling capacitor behind
// them the bottom: the low middle stays.
voice = gl.bell(320, 0.6, 1.7) : gl.lp1(4500);
// "Tone controls": bass, middle and treble, each with a range of its own.
eq = gl.lo1(180, gl.db(20 * (bass - 0.5)), 1) : gl.lo1(1800, 1, gl.db(20 * (treb - 0.5)));
comp = gl.levelled(drive, 0.2, -20.2, 3.9);
process = gl.upX : v1 : v2 : gl.dnX : voice : eq : gl.out(comp, level);
