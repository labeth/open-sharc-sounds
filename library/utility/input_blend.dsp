// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-841
declare name "Input Blend";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Fades from the left input to the right one with a pedal, or mixes the two: joins two chains or two pickups into one.";
declare helix_class "utility";
declare helix_module "org.openhelix.utility.input_blend";
declare tags "utility,mixer,switch,pedal";

fx = library("fx_base.lib");
blend = hslider("[11]Blend[style:knob][unit:%][tooltip:Left input to right input; for a pedal]", 50, 0, 100, 0.1) * 0.01;
la = hslider("[12]Level A[style:knob][unit:dB][tooltip:Trim of the left input]", 0, -24, 12, 0.1);
lb = hslider("[13]Level B[style:knob][unit:dB][tooltip:Trim of the right input]", 0, -24, 12, 0.1);
inv = checkbox("[14]Invert B[tooltip:Turns the polarity of the right input]");
keep = hslider("[15]Stereo[style:knob][unit:%][tooltip:0 mixes to the middle, 100 keeps A left and B right]", 0, 0, 100, 1) * 0.01;

// "Left input": sets how much of it is heard.
// sine and cosine gains keep the loudness of two unrelated sounds; equal inputs meet at -3 dB each
a = *(fx.smo(fx.db(la) * cos(0.5 * fx.PI * blend)));
// "Right input": sets how much of it is heard.
b = *(fx.smo(fx.db(lb) * sin(0.5 * fx.PI * blend) * (1.0 - 2.0 * inv)));
w = fx.smo(keep);
// "Put together": mixes the two, or keeps one left and one right.
join(x, y) = fx.mix(x + y, x, w), fx.mix(x + y, y, w);
process = a, b : join : *(0.75), *(0.75);
