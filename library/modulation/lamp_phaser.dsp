// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Lamp Phaser";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Lamp and four photocells around unequal phase stages: a lopsided, throbbing swirl between phaser, tremolo and vibrato.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.lamp_phaser";
declare tags "phaser,throb,vintage";

fx = library("fx_line.lib");
// After the published circuit analyses of photocell phase shifters: four stages with 15 nF, 220 nF,
// 470 pF and 4.7 nF; the lamp's inertia and the cells' slow decay shape the sweep.
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:Pulse of the lamp]", 1.6, 0.2, 10, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Brightness swing of the lamp]", 75, 0, 100, 1) * 0.01;
vib = checkbox("[13]Vibrato[tooltip:Effect only: pitch wobble instead of swirl]");
drive = hslider("[14]Drive[style:knob][unit:%][tooltip:Preamp bend]", 30, 0, 100, 1) * 0.01;
lag = hslider("[21]Lamp[style:knob][unit:%][tooltip:Inertia of the lamp]", 50, 0, 100, 1) * 0.01;
sync = fx.syncMenu(22);

ph = fx.beat(fx.syncHz(sync, speed));
lamp = 0.5 + 0.48 * fx.smo(depth) * fx.sinp(ph) : fx.lp1c(fx.lpc(14.0 - 11.0 * lag));
light = fx.glide(6, 6.0 + 50.0 * lag, lamp * lamp * (1.4 + 0.6 * lag));
// conductance of a cell, about 1/250k (dark) to 1/5k (bright); corner f = conductance/(2 pi C)
cond = 4.0e-6 + 1.9e-4 * light * sqrt(max(0.0, light)) : min(4.0e-4);
st(cap) = fx.ap1(fx.apf(cond / (2.0 * fx.PI * cap) : fx.clamp(1.0, 11000.0)));
// "Into the phaser": presses strong moments softly.
pre = fx.record(drive) : fx.hp1(12);
// "Moving notches": four stages that turn parts of the wave, moved by a lamp that glows and fades.
cells = st(15e-9) : st(220e-9) : st(470e-12) : st(4.7e-9) : *(0.9 + 0.2 * light);
m = fx.mixK(15, 50) * (1.0 - vib) + vib;
process = fx.drymono : _, _, (pre : cells : *(fx.smo(1.0 - 0.4 * vib)) <: *(1.26), *(1.21)) : fx.raised(m, 3.2, fx.levelK(16));
