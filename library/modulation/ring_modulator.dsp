// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Ring Modulator";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Multiplies the sound by an oscillator: bells, robots and clangs; the pitch can follow an envelope or a slow sweep.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.ring_modulator";
declare tags "ring,metallic,robot";

fx = library("fx_tone.lib");
freq = hslider("[11]Freq[style:knob][unit:Hz][scale:log][tooltip:Oscillator frequency]", 330, 1, 4000, 0.1);
shape = hslider("[12]Shape[style:knob][unit:%][tooltip:Sine to square oscillator]", 0, 0, 100, 1) * 0.01;
sweep = hslider("[13]Sweep[style:knob][unit:st][tooltip:Slow sweep of the frequency]", 0, 0, 24, 0.1);
rate = hslider("[14]Rate[style:knob][unit:Hz][scale:log][tooltip:Rate of the sweep]", 0.4, 0.05, 10, 0.01);
touch = hslider("[21]Touch[style:knob][unit:st][tooltip:Picking raises or lowers the frequency]", 0, -24, 24, 0.1);
tone = hslider("[22]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut of the effect]", 7, 0.5, 16, 0.1) * 1000.0;

e(x) = x : fx.env(2, 180) : *(3.0) : min(1.0);
// 20 kHz at most: Freq, Sweep and Touch together ask for 64 kHz, and a phase takes no step of a whole cycle
car(x) = fx.sinq(fx.phasor(min(20000.0, fx.smo(freq) * fx.xp2((sweep * fx.sinp(fx.phasor(rate))
  + touch * e(x)) / 12.0))));
sq(c) = fx.sat(c * (1.0 + 2.0 * fx.smo(shape))) * fx.smo(1.0 - 0.35 * shape);
// "Multiply by a tone": turns each tone into two others, like a bell or a robot.
ring(x) = fx.hp1(60, x) * sq(car(x)) : fx.lp2(tone);
process = fx.lifted1(60, 4.0, 3.3, (ring <: _, _));
