// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Chorus Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Repeats that drift in pitch, a little more on every pass, opposite on the two sides.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.chorus_delay";
declare tags "delay,modulated,lush,sync";

fx = library("fx_line.lib");
time = fx.timeK(11, 460); fb = fx.fbackK(12, 45);
depth = hslider("[13]Depth[style:knob][unit:%][tooltip:Amount of pitch movement]", 40, 0, 100, 1) * 0.01;
rate = hslider("[14]Rate[style:knob][unit:Hz][scale:log][tooltip:Speed of the movement]", 0.6, 0.05, 6, 0.01);
hc = fx.highcutK(21, 6); lc = fx.lowcutK(22, 90);
sync = fx.syncMenu(23);

amp = fx.smo(depth * min(150.0, 90.0 / rate)); l = fx.sinp(fx.phasor(rate));
// "Swaying echoes": echoes that fade, with a pitch that sways a little.
// the sweep sits in a short line behind the long one, so the long line keeps whole-sample reads
line(s) = fx.cleanecho(fx.timeS(sync, time), fx.dlc(400, 8.0 + amp * (1.0 + s * l))
  : fx.colour(hc, lc), fb);
process = fx.insert(32, 0, (line(1.0), line(-1.0)));
