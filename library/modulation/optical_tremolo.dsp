// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Optical Tremolo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A lamp and a photocell: quick to open, slow to close, so the pulse is choppy and uneven.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.optical_tremolo";
declare tags "tremolo,optical,vintage";

fx = library("fx_tone.lib");
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:Pulse rate]", 5, 0.5, 14, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Depth of the pulse]", 75, 0, 100, 1) * 0.01;
lag = hslider("[13]Cell Lag[style:knob][unit:ms][scale:log][tooltip:Release time of the photocell]", 35, 5, 150, 1);
shape = hslider("[14]Shape[style:knob][unit:%][tooltip:Sine to hard lamp switching]", 50, 0, 100, 1) * 0.01;
sync = fx.syncMenu(15);

ph = fx.beat(fx.syncHz(sync, speed));
lamp = fx.clamp(0.0, 1.0, 0.5 + (0.5 + 2.5 * fx.smo(shape)) * fx.sinp(ph));
cell = fx.glide(4.0, lag, lamp);
gain = 1.0 - fx.smo(depth) * cell * (1.6 - 0.6 * cell);
process = *(gain), *(gain) : fx.out2(fx.levelK(16) + 5.5);
