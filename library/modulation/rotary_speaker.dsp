// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Rotary Speaker";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Horn and drum in one cabinet: Doppler, level and tone turn with each rotor, two microphones, a drive stage and real spin-up times.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.rotary_speaker";
declare tags "rotary,organ,doppler";

fx = library("fx_line.lib");
// J. O. Smith, S. Serafin, J. Abel, D. Berners, "Doppler simulation" (rotating horn), DAFx 2002.
mode = nentry("[11]Rotor[style:radio{'Slow':0;'Fast':1;'Brake':2}][tooltip:The rotors take their time to change]", 0, 0, 2, 1) : int;
fastk = hslider("[12]Fast Rate[style:knob][unit:Hz][tooltip:Horn speed on Fast]", 6.7, 4, 9, 0.1);
slowk = hslider("[13]Slow Rate[style:knob][unit:Hz][tooltip:Horn speed on Slow]", 0.8, 0.3, 2, 0.01);
drive = hslider("[14]Drive[style:knob][unit:%][tooltip:Valve amplifier]", 25, 0, 100, 1) * 0.01;
bal = hslider("[15]Horn Drum[style:knob][unit:%][tooltip:0 drum only, 100 horn only]", 50, 0, 100, 1) * 0.01;
mics = hslider("[16]Mic Spread[style:knob][unit:%][tooltip:Angle between the two microphones]", 70, 0, 100, 1) * 0.005;
accel = hslider("[21]Accel[style:knob][unit:x][tooltip:How fast the rotors change speed]", 1, 0.3, 4, 0.1);
dist = hslider("[22]Distance[style:knob][unit:%][tooltip:Far microphones hear less level change]", 40, 0, 100, 1) * 0.01;

target = select3(mode, slowk, fastk, 0.0);
hornhz = fx.glide(900.0 / accel, 1400.0 / accel, target);
drumhz = fx.glide(3800.0 / accel, 3200.0 / accel, target * 0.86);
ph = fx.phasor(hornhz); pd = fx.phasor(drumhz);
g = 1.0 + 5.0 * drive * drive;
// "Amplifier": presses strong moments softly.
amp = *(fx.smo(g)) : fx.satb(0.1) : fx.hp1(20) : *(fx.smo(pow(g, -0.8)));
near = fx.smo(1.0 - 0.7 * dist);
// towards the microphone = 1: shorter path, louder, brighter
horn(o, x) = fx.dlc(128, 24.0 - 19.0 * c, x) <: fx.lp1(1800), _
  : \(l, w).((l + (0.45 + 0.55 * near * c + 0.15) * (w - l)) * (1.0 + 0.55 * near * c))
with { c = fx.sinp(fx.shift(o, ph)); };
drum(o, x) = fx.dll(128, 30.0 - 10.0 * c, x) * (1.0 + 0.4 * near * c)
  with { c = fx.sinp(fx.shift(o, pd)); };
// "Low and high apart": sends the low part to the drum and the high part to the horn.
xl = fx.svfg(fx.gtan(800.0), 1.4142) : _, !, _;
gh = fx.smo(1.4 * min(1.0, 2.0 * bal)); gd = fx.smo(1.3 * min(1.0, 2.0 - 2.0 * bal));
// "Turning horn and drum": speakers that turn, heard by two microphones.
cab(lo, hi) = gd * drum(0.0, lo) + gh * horn(0.0, h2), gd * drum(sp, lo) + gh * horn(sp, h2)
with { sp = fx.smo(mics); h2 = hi : fx.lp2(7500); };
process = fx.mono : amp : xl : cab : fx.out2(fx.levelK(23) - 2.5);
