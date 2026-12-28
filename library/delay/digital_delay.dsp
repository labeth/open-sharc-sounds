// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Digital Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Clean stereo repeats; a new delay time fades in without a pitch glide. Duck holds the repeats back while you play.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.digital_delay";
declare tags "delay,clean,stereo,sync,dynamic,lead";

fx = library("fx_line.lib");
time = fx.timeK(11, 420); fb = fx.fbackK(12, 35);
hc = fx.highcutK(13, 9); lc = fx.lowcutK(21, 60);
sync = fx.syncMenu(14);
width = hslider("[22]Width[style:knob][unit:%][tooltip:Stereo width of the repeats]", 100, 0, 100, 1) * 0.01;

duck = fx.duckK(23); sens = fx.ducksensK(24); rel = fx.duckrelK(25);
line = fx.cleanecho(fx.timeS(sync, time), fx.colour(hc, lc), fb);
process = fx.insert(28, 0, fx.ducked(26, duck, sens, rel, (line, line : fx.stereowidth(fx.smo(width)))));
