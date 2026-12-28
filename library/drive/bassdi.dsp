// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Bass Preamp DI";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Bass preamplifier with valve-style drive, amp voicing and a direct blend: a finished recorded sound";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.bassdi";
declare tags "bass,preamp,direct,amp like";

gl = library("guitar.lib")[OS = 4;];

drive = gl.driveKnob(1, 4);
pres = hslider("[02]Presence[style:knob][tooltip:Upper harmonics into the drive section]", 5, 0, 10, 0.1) / 10;
blend = hslider("[03]Blend[style:knob][tooltip:0 is the direct signal, 10 the driven and voiced one]", 6, 0, 10, 0.1) / 10;
bass = hslider("[04]Bass[style:knob][unit:dB][tooltip:Low shelf at 100 Hz]", 2, -12, 12, 0.5);
treb = hslider("[05]Treble[style:knob][unit:dB][tooltip:High shelf at 2.5 kHz]", 0, -12, 12, 0.5);
level = gl.levelKnob(6);

hot =
    gl.lo1(1200, 0.7, 0.7 + 4 * pres * pres)
    : gl.upX
    : gl.gainX(1.2 + 40 * gl.taper(drive))
    : gl.asymX(0.7, 1.2)
    : gl.hpX(30)
    : gl.gainX(1.5)
    : gl.softlimX(0.9)
    : gl.dnX;
// Fixed speaker voice: middle dip, bump at 90 Hz, roll-off from 4 kHz.
spk = gl.bell(500, 0.6, 0.45) : gl.bell(90, 1, 1.4) : gl.lpq(4300, 0.8);
comp = gl.db(gl.levelled(drive, -0.6, -20.6, 7.4));
process(x) =
    gl.mix(x, spk(hot(x)) * comp * 1.3, blend)
    : gl.loshelf(100, 0.7, gl.db(bass))
    : gl.hishelf(2500, 0.7, gl.db(treb))
    : gl.out(0, level);
