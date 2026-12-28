// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-841
declare name "Stereo Width";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Makes the image wider or narrower and keeps the bass in the middle.";
declare helix_class "utility";
declare helix_module "org.openhelix.utility.stereo_tool";
declare tags "utility,stereo,width,mono";

fx = library("fx_tone.lib");
width = hslider("[11]Width[style:knob][unit:%][tooltip:0 mono, 100 unchanged, 200 very wide]", 130, 0, 200, 1) * 0.01;
low = hslider("[12]Bass Mono[style:knob][unit:Hz][scale:log][tooltip:Below this the sides go to the middle]", 120, 20, 500, 1);
bal = hslider("[13]Balance[style:knob][unit:%][tooltip:Turns one side down]", 0, -100, 100, 1) * 0.01;

// "Width": moves the two sides together or apart, and keeps the lowest part in the middle.
ms(l, r) = m + s, m - s
  with { m = 0.5 * (l + r); s = 0.5 * (l - r) * fx.smo(width) : fx.hp2(low); };
process = ms : *(fx.smo(min(1.0, 1.0 - bal))), *(fx.smo(min(1.0, 1.0 + bal)))
  : fx.out2(fx.levelK(14));
