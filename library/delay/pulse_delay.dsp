// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Pulse Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The repeats pulse and swing between the sides in time with the delay.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.pulse_delay";
declare tags "delay,tremolo,pan,rhythm,sync";

fx = library("fx_line.lib");
time = fx.timeK(11, 500); fb = fx.fbackK(12, 55);
depth = hslider("[13]Pulse[style:knob][unit:%][tooltip:Depth of the pulse on the repeats]", 70, 0, 100, 1) * 0.01;
div = nentry("[14]Pulses[style:menu{'1':1;'2':2;'3':3;'4':4;'6':6;'8':8}][tooltip:Pulses per repeat]", 4, 1, 8, 1);
pan = hslider("[21]Pan[style:knob][unit:%][tooltip:The pulses change sides]", 60, 0, 100, 1) * 0.01;
soft = hslider("[22]Soft[style:knob][unit:%][tooltip:Hard to round pulses]", 60, 0, 100, 1) * 0.01;
hc = fx.highcutK(23, 6);
sync = fx.syncMenu(24);

s = fx.timeS(sync, time);
ph = fx.phasor(fx.FS * div / s);
l = fx.sat(fx.sinp(ph) * (1.0 + 5.0 * (1.0 - fx.smo(soft)))) : fx.lp1(90);
line = fx.cleanecho(s, fx.colour(hc, 80), fb);
d = fx.smo(depth); p = fx.smo(pan);
// "Pulsing echoes": echoes whose loudness goes up and down in time.
wet = line <: *(1.0 - d * (0.5 - 0.5 * l)), *(1.0 - d * (0.5 - 0.5 * l * (1.0 - 2.0 * p)));
process = fx.insert1(40, 1.0, wet);
