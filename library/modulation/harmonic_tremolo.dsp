// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Harmonic Tremolo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Bass and treble pulse in turn: the loudness hardly changes, the colour swims, close to a soft phaser.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.harmonic_tremolo";
declare tags "tremolo,vintage,phase";

fx = library("fx_tone.lib");
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:Pulse rate]", 3.6, 0.3, 12, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Depth of the pulse]", 80, 0, 100, 1) * 0.01;
split = hslider("[13]Split[style:knob][unit:Hz][scale:log][tooltip:Border between the two bands]", 650, 200, 2000, 1);
tilt = hslider("[14]Balance[style:knob][unit:%][tooltip:Low band to high band]", 50, 0, 100, 1) * 0.01;
spread = hslider("[15]Spread[style:knob][unit:%][tooltip:Offset between left and right]", 0, 0, 100, 1) * 0.005;
sync = fx.syncMenu(21);

ph = fx.beat(fx.syncHz(sync, speed));
d = fx.smo(depth); a = fx.smo(min(1.0, 2.0 - 2.0 * tilt)); b = fx.smo(min(1.0, 2.0 * tilt));
// "Low and high in turn": makes the low part louder while the high part gets quieter, and back.
side(o, x) = lo * a * (1.0 - d * m) + (x - lo) * b * (1.0 - d * (1.0 - m))
with { lo = fx.lp1(split, x); m = fx.uni(fx.sinp(fx.shift(o, ph))); };
process = side(0.0), side(fx.smo(spread)) : fx.out2(fx.levelK(16) + 3.6);
