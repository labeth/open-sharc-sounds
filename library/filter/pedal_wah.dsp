// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Pedal Wah";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The foot wah: a resonant peak that moves with the pedal, narrow in the low position and wider towards the toe.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.pedal_wah";
declare tags "filter,wah,pedal,expression";

fx = library("fx_tone.lib");
// Peak from about 350 Hz to 2.2 kHz with a Q from 8 to 4, as in published analyses of the
// single-inductor wah circuit.
pedal = hslider("[11]Pedal[style:knob][unit:%][tooltip:Expression pedal: heel to toe]", 45, 0, 100, 0.1) * 0.01;
low = hslider("[12]Heel[style:knob][unit:Hz][scale:log][tooltip:Peak with the pedal up]", 370, 150, 800, 1);
high = hslider("[13]Toe[style:knob][unit:Hz][scale:log][tooltip:Peak with the pedal down]", 2100, 900, 5000, 1);
sharp = hslider("[14]Sharpness[style:knob][unit:%][tooltip:Width of the peak]", 50, 0, 100, 1) * 0.01;
body = hslider("[21]Body[style:knob][unit:%][tooltip:Bass that passes beside the peak]", 25, 0, 100, 1) * 0.01;

g = fx.smoms(12, tan(fx.PI * low * pow(high / low, pedal) / fx.FS));
k = fx.smoms(12, fx.mix(0.13, 0.25, pedal) * pow(3.0, 1.0 - 2.0 * sharp));
wah = fx.svfg(g, k) : *(0.45 * fx.smo(body)), *(2.6 * k * fx.smo(pow(2.0, sharp))), ! :> fx.bound2;
process = fx.blend1(100, -0.8, fx.evened1(2.0, (wah <: _, _)));
