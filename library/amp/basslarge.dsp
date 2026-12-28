// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Large Bass Valve";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Large valve bass head: warm growl, much headroom, switchable middle";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.basslarge";
declare tags "amp,bass,tube,rock";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 5);
bass = gl.bassKnob(2, 5);
mid = gl.midKnob(3, 5);
treb = gl.trebleKnob(4, 5);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
midf = nentry("[07]Mid Freq[style:menu{'180 Hz':0;'360 Hz':1;'720 Hz':2;'1.4 kHz':3;'2.9 kHz':4}][tooltip:Centre of the middle control]", 1, 0, 4, 1);
ulo = checkbox("[08]Deep Scoop[tooltip:Deep scoop at 500 Hz with more bottom]");
uhi = checkbox("[09]Bright[tooltip:Treble lift]");

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
// The bias of this first triode moves the harmonics by 3 to 6 dB; no rule names it, only the record holds it, so a
// change of the record there is a change of the sound.
v1 = gl.gainX(0.6 + 20 * gl.taper(drive)) : gl.triodeX(1.7, 0.5) : gl.lpX(8000);
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.coupleX(12, 0.2) : gl.gainX(0.6) : gl.triodeX(2.5, 0.45) : gl.lpX(9000);
c(f) = gl.cut(gl.FS, f);
// Octaves from 180 Hz, the highest fundamental of a four-string bass at its twelfth fret.
fm = gl.pick(5, midf, (c(180), c(360), c(720), c(1440), c(2880)));
am = gl.db(20 * (mid - 0.5));
km = 1 / (0.8 * sqrt(am));
// "Tone controls": bass, middle and treble, each with a range of its own.
eq =
    gl.loshelf(70, 0.6, gl.db(20 * (bass - 0.5)))
    : gl.run1(2, gl.svfs(fm, km, 1, km * (am - 1), 0))
    : gl.hishelf(3000, 0.6, gl.db(20 * (treb - 0.5)))
   : gl.bell(500, 0.5, 1 - 0.7 * ulo) : gl.loshelf(90, 0.7, 1 + 0.5 * ulo) : gl.lo1(1800, 1, 1 + 0.9 * uhi);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa = gl.masterX(1.1, master) : gl.coupleX(15, 0.3) : gl.powerX(0.35, 0.12, 1, 0.95) : gl.lpX(9000);
comp = gl.levelled(drive, 6.8, -29.8, 7.4) + gl.mastered(master);
// "Warmth": more of the low middle, and a rounder top.
warm = gl.bell(200, 0.6, 1.4) : gl.lo1(1500, 1, 0.7);
process =
    gl.upX
    : v1
    : v2
    : gl.dnX
    : eq
    : gl.upX
    : pa
    : gl.dnX
    : warm
    : gl.trafo(14, 0.15)
    : gl.load(55, 0.2)
    : gl.out(comp, level);
