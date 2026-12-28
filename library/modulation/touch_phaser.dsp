// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Touch Phaser";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Notches that move with the playing: each hard note sweeps them, soft notes leave them still.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.touch_phaser";
declare tags "phaser,dynamic,funk";

fx = library("fx_tone.lib");
sens = hslider("[11]Sens[style:knob][unit:dB][tooltip:Raise it until hard notes sweep all the way]", 12, -6, 36, 0.5);
range = hslider("[12]Range[style:knob][unit:oct][tooltip:How far the notches move; negative goes down]", 3, -4, 4, 0.1);
place = hslider("[13]Rest[style:knob][unit:Hz][scale:log][tooltip:Centre of the notches without playing]", 220, 80, 3000, 1);
fback = hslider("[14]Feedback[style:knob][unit:%][tooltip:Peaks between the notches]", 35, -85, 85, 1) * 0.01;
atk = hslider("[21]Attack[style:knob][unit:ms][scale:log][tooltip:How fast the notches follow a note]", 8, 1, 200, 1);
rel = hslider("[22]Release[style:knob][unit:ms][scale:log][tooltip:How fast they return]", 250, 20, 2000, 1);

corner(e) = fx.apf(fx.sweep(fx.smo(place), 1.0, fx.smo(range) * e) : fx.clamp(40.0, 11000.0));
side(c) = *(fx.smo(1.0 - 0.5 * abs(fback))) : (+ : fx.bound2 : fx.stages(4, c)) ~ *(fx.smo(fback));
// "Notches that follow your hand": takes narrow ranges out of the sound, which move with how hard you play.
wet(x, y) = side(c, x), side(c, y) with { c = corner(fx.touch(sens, atk, rel, 0.5 * (x + y))); };
process = fx.lifted(50, 2.0, 4.1, wet);
