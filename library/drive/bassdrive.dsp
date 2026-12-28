// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Bass Overdrive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two-band bass overdrive: the lows stay clean and compressed under a driven upper band";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.bassdrive";
declare tags "bass,overdrive,clean blend";

gl = library("guitar.lib");

drive = hslider("[01]Drive[style:knob][tooltip:Gain of the upper band]", 5, 0, 10, 0.1) / 10;
xo = hslider("[02]Crossover[style:knob][unit:Hz][scale:log][tooltip:Frequency above which the sound is driven]", 250, 80, 1000, 5);
blend = hslider("[03]Blend[style:knob][tooltip:Level of the driven band]", 6, 0, 10, 0.1) / 10;
tone = hslider("[04]Tone[style:knob][tooltip:Treble of the driven band]", 5, 0, 10, 0.1) / 10;
low = hslider("[05]Low Level[style:knob][unit:dB][tooltip:Level of the clean lows]", 0, -12, 6, 0.5);
level = gl.levelKnob(6);

hot =
    gl.upX
    : gl.hpX(xo)
    : gl.gainX(3 + 90 * gl.taper(drive))
    : gl.asymX(0.6, 1)
    : gl.lpX(gl.span(900, 7000, tone))
    : gl.dnX;
lows = gl.lpq(xo, 0.6) : *(2) : gl.soft1 : *(0.5);
comp = gl.db(gl.levelled(drive, -2.1, -19.8, 6.7));
// The lows are 90 degrees behind at the crossover and the driven band 45 ahead: turned over, it adds to them.
process(x) = (lows(x) * gl.db(low) * 1.2 - blend * comp * hot(x) * 1.2) : gl.out(0, level);
