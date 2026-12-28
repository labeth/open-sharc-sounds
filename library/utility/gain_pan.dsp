// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-841
declare name "Gain and Pan";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Level, place, polarity and a mono switch: the first tool for lining up a chain.";
declare helix_class "utility";
declare helix_module "org.openhelix.utility.gain_pan";
declare tags "utility,gain,pan,phase";

fx = library("fx_base.lib");
gain = hslider("[11]Gain[style:knob][unit:dB][tooltip:Level change]", 0, -60, 12, 0.1);
pan = hslider("[12]Pan[style:knob][unit:%][tooltip:Left to right at constant level in the middle]", 0, -100, 100, 1) * 0.01;
inv = checkbox("[13]Invert[tooltip:Turns the polarity of both sides]");
one = checkbox("[14]Mono[tooltip:Both sides carry the sum]");
mute = checkbox("[15]Mute[tooltip:Silence without a click]");

g = fx.db(gain) * (1.0 - 2.0 * inv) * (1.0 - mute);
process = fx.stereowidth(fx.smo(1.0 - one))
  : *(fx.smo(g * min(1.0, 1.0 - pan))), *(fx.smo(g * min(1.0, 1.0 + pan)));
