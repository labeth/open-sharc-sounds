// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Swell Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Takes the pick away: each note fades into the delay like a bow or a pad.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.swell_delay";
declare tags "delay,swell,ambient,violin";

fx = library("fx_line.lib");
time = fx.timeK(11, 500); fb = fx.fbackK(12, 60);
rise = hslider("[13]Swell[style:knob][unit:ms][scale:log][tooltip:Fade-in time of each note]", 350, 30, 2000, 1);
sens = hslider("[14]Sens[style:knob][unit:dB][tooltip:Raise it if soft notes do not swell]", 0, -24, 24, 0.5);
hc = fx.highcutK(21, 5); lc = fx.lowcutK(22, 120);
sync = fx.syncMenu(23);
dry = checkbox("[24]Swell Dry[tooltip:The direct sound swells as well, 15 ms late]");

// the notes wait for the detector to close the gate before their pick, and the lines make up for it
EARLY = 720;                                                    // 15 ms
line = fx.cleanecho(max(200.0, fx.timeS(sync, time) - EARLY), fx.colour(hc, lc), fb);
k = fx.smo(dry);
// "Fade in, with echoes": lets each note come in slowly, and sends it to the echoes.
// the swelled pair feeds the lines, and the direct sound if asked for
swelled(x, y) = fx.mix(x, a, k), fx.mix(y, b, k), line(a), line(b)
with { v = 1.6 * fx.swell(rise, sens, x + y); a = (x @ EARLY) * v; b = (y @ EARLY) * v; };
process = swelled : fx.wmix2(fx.mixK(15, 60)) : fx.out2(fx.levelK(16));
