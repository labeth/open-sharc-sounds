// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-841
declare name "Side Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Delays each side by up to 50 ms and can turn its polarity: lines up two microphones or cabinets, or spreads a mono sound.";
declare helix_class "utility";
declare helix_module "org.openhelix.utility.side_delay";
declare tags "utility,delay,alignment,haas";

fx = library("fx_line.lib");
left = hslider("[11]Left[style:knob][unit:ms][tooltip:Delay of the left side]", 0, 0, 50, 0.01);
right = hslider("[12]Right[style:knob][unit:ms][tooltip:Delay of the right side]", 12, 0, 50, 0.01);
invl = checkbox("[13]Invert Left[tooltip:Turns the polarity of the left side]");
invr = checkbox("[14]Invert Rght[tooltip:Turns the polarity of the right side]");
one = checkbox("[15]Mono In[tooltip:Feeds both sides with the sum]");

// "Wait on one side": gives one side out a little later than the other.
side(ms, inv) = fx.dll(2500, fx.smoms(30, fx.ms2s(ms))) : *(fx.smo(1.0 - 2.0 * inv));
process = fx.stereowidth(fx.smo(1.0 - one)) : side(left, invl), side(right, invr)
  : fx.out2(fx.levelK(16));
