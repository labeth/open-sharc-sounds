// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Pattern Tremolo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Sixteen steps of on and off in a rhythm, from gate-like slices to soft pulses.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.pattern_tremolo";
declare tags "tremolo,slicer,rhythm,sync";

fx = library("fx_tone.lib");
pat = nentry("[11]Pattern[style:menu{'Eighths':0;'Gallop':1;'Off-beat':2;'Tresillo':3;'Clave':4;'Dotted':5;'Sixteens':6;'Broken':7}][tooltip:Which of the sixteen steps sound]", 1, 0, 7, 1) : int;
speed = hslider("[12]Speed[style:knob][unit:Hz][scale:log][tooltip:Four steps per cycle]", 2, 0.25, 8, 0.01);
depth = hslider("[13]Depth[style:knob][unit:%][tooltip:Level between the steps]", 90, 0, 100, 1) * 0.01;
len = hslider("[14]Length[style:knob][unit:%][tooltip:Length of an open step]", 70, 10, 100, 1) * 0.01;
soft = hslider("[15]Soft[style:knob][unit:ms][tooltip:Edges of the steps]", 5, 1, 60, 1);
sync = fx.syncMenu(16);
pan = hslider("[21]Pan[style:knob][unit:%][tooltip:Steps move from side to side]", 0, 0, 100, 1) * 0.01;

// bit k = step k
bits = (21845, 56797, 52428, 18761, 5193, 37449, 65535, 27437) : fx.sel(8, pat);
hz = fx.syncHz(sync, speed);
pos = fx.steps(16, hz * 0.25); step = pos : _, !; fr = pos : !, _;
open = float((bits >> step) & 1) * (fr < len);
e = fx.glide(soft, soft, open);
side = fx.glide(8, 8, float(step & 1) * 2.0 - 1.0) * fx.smo(pan);
gain = 1.0 - fx.smo(depth) * (1.0 - e);
process = *(gain * (1.0 - max(0.0, side))), *(gain * (1.0 + min(0.0, side)))
  : fx.out2(fx.levelK(22) + 3.0);
