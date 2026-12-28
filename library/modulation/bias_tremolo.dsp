// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Bias Tremolo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Volume moves by shifting the bias of the output valves: quiet moments also turn darker and a little grainy.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.bias_tremolo";
declare tags "tremolo,valve,vintage";

fx = library("fx_tone.lib");
speed = hslider("[11]Speed[style:knob][unit:Hz][scale:log][tooltip:Pulse rate]", 4.5, 0.5, 12, 0.01);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:How far the bias moves]", 65, 0, 100, 1) * 0.01;
grit = hslider("[13]Grit[style:knob][unit:%][tooltip:Crossover bend in the quiet part]", 30, 0, 100, 1) * 0.01;
sync = fx.syncMenu(14);

ph = fx.beat(fx.syncHz(sync, speed));
l = fx.uni(fx.sinp(ph)) : \(u).(u * (0.55 + 0.45 * u));           // rests in the quiet part
dip = fx.smo(depth) * (1.0 - l);
gain = (1.0 - 0.93 * dip) : fx.lp1(60);
dead = fx.smo(grit * 0.03) * dip;
// "Trembling valve": makes the sound louder and quieter, and a little rough where it is quiet.
valve(x) = (x - fx.clamp(0.0 - dead, dead, x) * 0.8) * gain : fx.lp1c(fx.smo(1.0) - 0.62 * dip);
process = valve, valve : fx.out2(fx.levelK(15) + 2.5);
