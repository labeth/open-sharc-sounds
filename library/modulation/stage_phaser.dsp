// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Stage Phaser";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Studio phaser with a choice of 2 to 12 stages; more stages, more notches.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.stage_phaser";
// Over the limit of its class: twelve stages on each side, swept apart by Spread. Eight
// stages cost 6.4 %, one side for both 4.7 %.
declare helix_test "cycles=9";
declare tags "phaser,studio,stereo";

fx = library("fx_tone.lib");
speed = fx.speedK(11, 0.18, 0.01, 10);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Range of the sweep]", 65, 0, 100, 1) * 0.01;
nst = nentry("[13]Stages[style:menu{'2':0;'4':1;'6':2;'8':3;'10':4;'12':5}][tooltip:Two stages make one notch]", 5, 0, 5, 1) : int;
fback = hslider("[14]Feedback[style:knob][unit:%][tooltip:Resonance; negative moves the peaks]", 35, -90, 90, 1) * 0.01;
center = hslider("[21]Center[style:knob][unit:Hz][scale:log][tooltip:Middle of the sweep]", 900, 150, 4000, 1);
wave = nentry("[22]Wave[style:menu{'Sine':0;'Triangle':1;'Square':2}][tooltip:Shape of the sweep]", 0, 0, 2, 1) : int;
sync = fx.syncMenu(23);
spread = hslider("[24]Spread[style:knob][unit:%][tooltip:Sweep offset between left and right]", 60, 0, 100, 1) * 0.0025;

ph = fx.beat(fx.syncHz(sync, speed));
mid = fx.smo(center); range = fx.smo(depth * 2.5);
coef(o) = fx.apf(fx.sweep(mid, range, fx.lfo(wave, fx.shift(o, ph)) : fx.lp1(15)));
pair(c) = fx.ap1(c) : fx.ap1(c);
w(i) = fx.smo(float(nst == i));
run(c, x) = a * w(0) + b * w(1) + d * w(2) + e * w(3) + f * w(4) + g * w(5)
with { a = pair(c, x); b = pair(c, a); d = pair(c, b); e = pair(c, d); f = pair(c, e); g = pair(c, f); };
// "Moving notches": turns parts of the wave and sends some of it round again.
side(o) = *(fx.smo(1.0 - 0.55 * abs(fback))) : (+ : fx.bound2 : run(coef(o))) ~ *(fx.smo(fback));
process = fx.lifted(50, 1.5, 4.1, (side(0.0), side(fx.smo(spread))));
