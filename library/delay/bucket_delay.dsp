// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Bucket Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Bucket-brigade repeats: the longer the time, the slower the clock and the darker the sound; soft clipping and a gentle clock sweep.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.bucket_delay";
declare tags "delay,analog,bbd";

fx = library("fx_line.lib");
// C. Raffel, J. O. Smith, "Practical modeling of bucket-brigade device circuits", DAFx 2010;
// M. Holters, J. Parker, "A combined model for a bucket-brigade device and its input and output
// filters", DAFx 2018.
time = hslider("[11]Time[style:knob][unit:ms][scale:log][tooltip:Time between repeats]", 320, 20, 800, 1);
fb = fx.fbackK(12, 45);
mod = hslider("[13]Mod[style:knob][unit:%][tooltip:Clock sweep: chorus on the repeats]", 25, 0, 100, 1) * 0.01;
rate = hslider("[14]Rate[style:knob][unit:Hz][scale:log][tooltip:Speed of the clock sweep]", 0.7, 0.1, 8, 0.01);
grit = hslider("[21]Grit[style:knob][unit:%][tooltip:Level into the delay chips]", 35, 0, 100, 1) * 0.01;
tone = hslider("[22]Tone[style:knob][unit:%][tooltip:Filters before and after the chips]", 50, 0, 100, 1) * 0.01;
sync = fx.syncMenu(23);

ms = fx.syncMs(sync, time, 800.0);
d = fx.motor(90, float(fx.whole(fx.ms2s(ms))));
sway = d * fx.smo(mod * min(0.004, 1.6 / (ms * rate))) * fx.trip(fx.phasor(rate));
// 4096 stages: clock = 4096/(2 d); the filters stay below a third of it
cut = min(7500.0, 0.33 * 2048000.0 / ms) * (0.45 + 0.8 * tone) : fx.clamp(900.0, 9000.0);
chip = fx.lpq(cut, 0.75) : fx.record(grit) : fx.dllsway(48000, d, sway);
// "Echoes": what comes out goes in again a little later, each time quieter.
line = fx.echo(chip, fx.lpq(cut, 0.6) : fx.hp1(60), fx.smo(fb));
process = fx.insert1(32, 0, (line <: _, _));
