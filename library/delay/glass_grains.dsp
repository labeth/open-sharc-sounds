// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Glass Grains";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Backward grains an octave up between the repeats: glassy echoes that grow in the feedback.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.glass_grains";
declare tags "delay,reverse,octave,ambient,shimmer";

fx = library("fx_line.lib");
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Time between repeats]", 520, 100, 1200, 1);
fb = hslider("[12]Feedback[style:knob][unit:%][tooltip:Number of repeats]", 50, 0, 90, 1) * 0.01;
pitch = nentry("[13]Pitch[style:menu{'-1 Oct':0;'Unison':1;'Fifth':2;'+1 Oct':3;'+2 Oct':4}][tooltip:Pitch of the grains]", 3, 0, 4, 1) : int;
dir = checkbox("[14]Forward[tooltip:Grains run forwards instead of backwards]");
grain = hslider("[21]Grain[style:knob][unit:ms][scale:log][tooltip:Length of a grain; the longer it is, the later it comes between the repeats]", 240, 60, 400, 1);
hc = fx.highcutK(22, 6);
blend = hslider("[23]Plain[style:knob][unit:%][tooltip:Unshifted repeats in the blend]", 25, 0, 100, 1) * 0.01;
sync = fx.syncMenu(24);

r0 = select2(pitch > 2, select3(pitch, 0.5, 1.0, 1.5), select2(pitch - 3, 2.0, 4.0));
turned = fx.quietly(select2(dir, 0.0 - r0, r0)); r = turned : _, !;
speed = abs(1.0 - r); size = min(fx.ms2s(grain), 48000.0 / max(0.25, speed));
gw = fx.smoms(60, size * speed);                                // distance that a grain travels
d = fx.motor(80, float(fx.whole(fx.ms2s(fx.syncMs(sync, time, 1200.0)))));
n = 131000;
rd(x) = fx.grainrd(n, max(64.0, d - 0.25 * gw), 0.5 * size, r, x) * 0.9 * (turned : !, _);
// "Glassy pieces": plays the sound again in small pieces, at another pitch and, if you like, backwards, and
// again from its own echo. Plain mixes in the echo as it was.
line(x) = loop ~ _ with { loop(y) = fx.mix(a, b, fx.lag(blend))
  with { u = fx.bound2(x + fx.lag(fb) * y); a = rd(u) : fx.lp1(hc) : fx.hp1(140);
  b = fx.dll(n, d, u) : fx.lp1(hc); }; };
process = fx.insert1(34, 0, (line <: _, fx.dli(1024, 700)));
