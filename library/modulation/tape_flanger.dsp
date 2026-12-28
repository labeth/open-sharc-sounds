// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Tape Flanger";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two machines in step: the effect copy runs from behind the dry copy to ahead of it, through zero, where everything (or nothing) sounds. The direct sound comes as late as the copies drift, 3 ms at first.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.tape_flanger";
declare tags "flanger,tape,through-zero";

fx = library("fx_line.lib");
speed = fx.speedK(11, 0.12, 0.02, 4);
depth = hslider("[12]Depth[style:knob][unit:ms][tooltip:How far the copies drift apart]", 2.5, 0, 6, 0.1);
offset = hslider("[13]Offset[style:knob][unit:ms][tooltip:Moves the crossing point off centre]", 0, -3, 3, 0.1);
inv = checkbox("[14]Invert[tooltip:Cancels at the crossing point instead of adding]");
wow = hslider("[21]Wow[style:knob][unit:%][tooltip:Uneven speed of the machines]", 15, 0, 100, 1) * 0.01;
sync = fx.syncMenu(22);

ph = fx.beat(fx.syncHz(sync, speed));
shaky = 2.0 * wow;
// the dry machine runs just far enough behind for the other one to overtake it
dry = fx.smo(fx.ms2s(depth + shaky + max(0.0, 0.0 - offset) + 0.05));
m(o) = dry + fx.ms2s(fx.smo(offset) + fx.smo(depth) * fx.sinp(fx.shift(o, ph)) + fx.smo(shaky) * fx.rndlfo(5, 0.9));
sg = fx.smo(1.0 - 2.0 * inv);
// "Two tapes": the sound twice, one of them a little earlier or later than the other.
side(o, x) = fx.dlc(1024, dry, x), sg * fx.dlc(1024, m(o), x);
process = side(0.0), side(0.06) : \(a, b, c, d).(a, c, b, d) : fx.raised(fx.mixK(15, 50), 3.3, fx.levelK(16));
