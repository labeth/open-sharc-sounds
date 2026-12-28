// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Touch Wah";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The harder you play, the further the filter opens (or closes): low-pass, band-pass or high-pass.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.touch_wah";
declare tags "filter,envelope,funk,dynamic";

fx = library("fx_tone.lib");
sens = hslider("[11]Sens[style:knob][unit:dB][tooltip:Raise it until hard notes open the filter fully]", 12, -6, 36, 0.5);
range = hslider("[12]Range[style:knob][unit:oct][tooltip:How far the filter moves; negative goes down]", 3, -5, 5, 0.1);
base = hslider("[13]Frequency[style:knob][unit:Hz][scale:log][tooltip:Filter at rest]", 260, 60, 4000, 1);
res = hslider("[14]Resonance[style:knob][unit:%][tooltip:Sharpness of the filter]", 60, 0, 100, 1) * 0.01;
type = nentry("[21]Type[style:menu{'Low Pass':0;'Band Pass':1;'High Pass':2}][tooltip:Kind of filter]", 1, 0, 2, 1) : int;
atk = hslider("[22]Attack[style:knob][unit:ms][scale:log][tooltip:How fast it follows a note]", 6, 1, 100, 1);
rel = hslider("[23]Release[style:knob][unit:ms][scale:log][tooltip:How fast it returns]", 180, 20, 1500, 1);

k = fx.res2k(0.85 * res);
wet(x, y) = flt(x), flt(y) with { e = fx.touch(sens, atk, rel, 0.5 * (x + y));
  up = fx.smo(range) * e; // octaves
  g = fx.gtanf(fx.sweep(fx.smo(base), 1.0, up) : max(30.0));
  flt = fx.svftype(type, g, k) : *(fx.smo(1.6 * fx.svfeven(type))) : fx.bound2; };
process = fx.blend(100, -0.9, fx.evened(4.0, wet));
