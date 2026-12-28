// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Bit Crusher";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Fewer bits and fewer samples: hiss that follows the note, and mirror tones that jump about it when the clock moves.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.bit_crusher";
declare tags "lofi,digital,crusher,sync";

fx = library("fx_tone.lib");
bits = hslider("[11]Bits[style:knob][unit:bit][tooltip:Resolution]", 8, 2, 16, 0.1);
rate = hslider("[12]Rate[style:knob][unit:kHz][scale:log][tooltip:Sample rate]", 12, 0.5, 48, 0.1) * 1000.0;
smooth = hslider("[13]Smooth[style:knob][unit:%][tooltip:Filters around the converter: 0 leaves all mirror tones]", 0, 0, 100, 1) * 0.01;
sweep = hslider("[14]Sweep[style:knob][unit:oct][tooltip:An oscillator moves the sample rate]", 0, 0, 3, 0.1);
speed = fx.speedK(21, 0.5, 0.05, 10);
sync = fx.syncMenu(22);
drive = hslider("[23]Drive[style:knob][unit:dB][tooltip:Level into the converter, taken back after it]", 12, 0, 30, 0.5);

clock = fx.clamp(200.0, fx.FS, rate * fx.xp2(fx.smo(sweep) * fx.sinp(fx.beat(fx.syncHz(sync, speed)))));
// a sample is due whenever the clock's phase passes 1; at the full rate every one is
tick = (+(clock / fx.FS) : \(p).(p - floor(p))) ~ _ <: _, _' : \(p, q).((p <= q) | (clock > 0.999 * fx.FS));
fc = min(20000.0, rate * (2.0 - 1.58 * smooth));
g = fx.db(drive); up = fx.smo(g); down = fx.smo(1.0 / g);
// "Coarse steps": keeps fewer samples and fewer heights of the wave, as old games did.
wet = *(up) : fx.lp2(fc) : fx.clamp(-1.0, 1.0) : fx.hold(tick) : fx.quant(bits) : fx.lp2(fc) : fx.lp2(fc) : fx.hp1(20) : *(down);   // a slow clock mirrors noise down to 0 Hz
process = fx.blend(100, 0, (wet, wet));
