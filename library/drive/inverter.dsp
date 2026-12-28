// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Inverter Drive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Overdrive from logic inverters used as amplifiers: soft symmetric rails, fuzzy bloom at high gain";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.inverter";
declare tags "overdrive,fuzz,lo-fi";

gl = library("guitar.lib");

drive = gl.driveKnob(1, 5);
tone = gl.toneKnob(2, 4);
level = gl.levelKnob(3);
volt = hslider("[04]Supply[style:knob][tooltip:Supply voltage: lower values clip earlier and softer]", 5, 0, 10, 0.1) / 10;

// A CMOS inverter with feedback has a smooth S-shaped transfer; the pull-up is the weaker half.
v = 0.35 + 0.8 * volt;
// "One stage": turns the wave over, makes it stronger and presses its tops.
inv(g) = gl.gainX(0 - g) : gl.asymX(v, 0.8 * v);
comp = gl.levelled(drive, -13.0, -10.1, 3.5);
process =
    gl.hp1(40)
    : gl.upX
    : inv(2 + 50 * gl.taper(drive))
    : gl.hpX(70)
    : gl.lpX(6000)
    : inv(5)
    : gl.dnX
    : gl.lp1(gl.span(1200, 11000, tone))
    : *(1 / v)
    : gl.out(comp, level);
