// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Barber Phaser";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Notches that rise (or fall) for ever: each fades in at the bottom and out at the top.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.barber_phaser";
declare tags "phaser,endless,psychedelic,sync";

fx = library("fx_tone.lib");
// F. Esqueda, V. Valimaki, J. Parker, "Barberpole phasing and flanging illusions", DAFx 2015:
// cascaded notch filters whose depth follows their place in the sweep. The notches of the
// right side lie halfway between those of the left.
speed = hslider("[11]Speed[style:knob][unit:Hz][tooltip:Octaves per second; negative falls]", 0.15, -2, 2, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Depth of the notches]", 95, 0, 100, 1) * 0.01;
width = hslider("[13]Width[style:knob][unit:%][tooltip:Width of the notches]", 45, 5, 100, 1) * 0.01;
low = hslider("[14]Low[style:knob][unit:Hz][scale:log][tooltip:Where the notches start]", 110, 60, 400, 1);
sync = fx.syncMenu(21);
N = 3; SPAN = 5.0;                                              // notches; octaves from bottom to top
// in time with the song a notch climbs (or falls) an octave per division
rate = fx.syncHz(sync, abs(speed)) : max(0.0001); falls = speed < 0.0;
// the counter runs upwards only: falling is taken from where the notch is when the direction turns
way = fx.beat(rate / SPAN) * (1.0 - 2.0 * falls);
ph = (way + (turned ~ _)) : wrap with { turned(from) = select2(falls != falls', from, from + way' - way); wrap(x) = x - floor(x); };
k = fx.smo(2.0 * width + 0.05); dep = fx.smo(depth); lo = fx.smo(low);
notch(i, o, x) = x - dep * win * k * (fx.svfg(fx.gtanf(fx.sweep(lo, SPAN, u)), k, x) : !, _, !)
with { u = fx.shift(i / N, fx.shift(o, ph)); t = 4.0 * u * (1.0 - u); win = t * (2.0 - t); };
// "Moving notches": takes narrow ranges out of the sound, which seem to climb without an end.
side(o) = seq(i, N, notch(i, o));
process = fx.blend(100, 5.4, (side(0.0), side(0.5 / N)));
