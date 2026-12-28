// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Bucket Chorus";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Bucket-brigade delay with a moving clock: the delay is the reciprocal of the clock, band limited, lightly compressed; the clocks of the two sides run up to a quarter cycle apart.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.bucket_chorus";
declare tags "chorus,analog,bbd";

fx = library("fx_line.lib");
// Clock and filter behaviour after C. Raffel and J. O. Smith, "Practical modeling of
// bucket-brigade device circuits", DAFx 2010.
speed = fx.speedK(11, 0.9, 0.05, 8);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Amount of clock movement]", 50, 0, 100, 1) * 0.01;
tone = hslider("[13]Tone[style:knob][unit:%][tooltip:Filters around the delay chip]", 60, 0, 100, 1) * 0.01;
drive = hslider("[14]Drive[style:knob][unit:%][tooltip:Level into the delay chip]", 25, 0, 100, 1) * 0.01;
width = hslider("[21]Width[style:knob][unit:%][tooltip:Sweep offset between left and right]", 100, 0, 100, 1) * 0.0025;
sync = fx.syncMenu(22);

hz = fx.syncHz(sync, speed);
ph = fx.beat(hz); travel = fx.smo(depth * min(0.55, 0.45 / hz));
clock(o) = 1.0 + travel * fx.trip(fx.shift(o, ph)) : fx.lp1(20);
cut = 2500.0 * pow(4.5, tone);
g = 0.7 + 2.0 * drive;
// "Before the chip": takes off the sharpest top.
into = fx.lpq(cut, 0.8) : *(fx.smo(g));
// "Swaying copy": a copy that comes a little later, and whose pitch sways.
chip(o) = fx.dlc(1024, 250.0 / clock(o)) : fx.sat : *(fx.smo(1.0 / g)) : fx.lpq(cut, 0.6) : fx.hp1(40);
process = fx.lifted1(50, 2.0, 2.1, (into <: chip(0.0), chip(fx.smo(width))));
