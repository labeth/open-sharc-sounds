// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Drift Chorus";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Pitch wanders at random instead of sweeping: from a worn tape machine to two players in unison.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.drift_chorus";
declare tags "chorus,random,lofi";

fx = library("fx_line.lib");
rate = hslider("[11]Rate[style:knob][unit:Hz][scale:log][tooltip:How often the pitch changes direction]", 1.6, 0.2, 10, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Size of the pitch drift]", 45, 0, 100, 1) * 0.01;
tone = fx.toneK(13, 7);
flut = hslider("[14]Flutter[style:knob][unit:%][tooltip:Fast shake on top]", 15, 0, 100, 1) * 0.01;
link = hslider("[21]Link[style:knob][unit:%][tooltip:100 moves both sides together]", 0, 0, 100, 1) * 0.01;

amp = fx.smo(depth * min(4.0, 3.4 / rate)); fa = fx.smo(flut * 0.12);
a = fx.rndlfo(1, rate); b = fx.rndlfo(2, rate * 0.93); f = fx.rndlfo(3, 13.0) * fa;
bb = fx.mix(b, a, fx.smo(link));
// "Drifting copy": a copy that comes a little later, and whose pitch wanders.
line(m) = fx.dlc(1024, fx.ms2s(6.0 + amp * (1.0 + m) + f)) : fx.lp2(tone);
process = fx.lifted(60, 1.0, 2.4, (line(a), line(bb)));
