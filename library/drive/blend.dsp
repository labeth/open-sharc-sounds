// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Blend Drive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Transparent overdrive: a clean path is faded against a germanium-clipped one by one drive control";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.blend";
declare tags "overdrive,transparent,boost,clean blend";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Drive[style:knob][tooltip:Fades from the clean path to the clipped one while raising its gain]", 4, 0, 10, 0.1) / 10;
tone = hslider("[02]Treble[style:knob][tooltip:Treble shelf above 400 Hz, flat at 5]", 6, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
bass = hslider("[04]Bass[style:knob][tooltip:Low end of the clean path]", 6.5, 0, 10, 0.1) / 10;

// The clipped path hears the middle only; two germanium diodes to ground after 1k, limit 0.35 V.
hot =
    gl.upX
    : gl.gainX(1.5 + 45 * drive * drive)
    : gl.hpX(320)
    : gl.lpX(3200)
    : gl.softlimX(0.36)
    : gl.dnX;
low = gl.lp1(340 + 500 * bass) * (0.4 + bass * 1.2);
clean = gl.loshelf(180, 0.7, gl.db(16 * (bass - 0.5)));
// "Clean, bass and rough": adds the clean sound, its low part and a rough copy. The gain is set here.
sumup(x) = clean(x) * (1 - 0.75 * drive) + 0.7 * drive * low(x) + 1.7 * sqrt(drive) * hot(x);
comp = gl.levelled(drive, 1.2, -34.0, 16.2);
process = gl.hp1(20) : sumup : gl.lo1(1000, 1, gl.db(18 * (tone - 0.5))) : gl.out(comp, level);
