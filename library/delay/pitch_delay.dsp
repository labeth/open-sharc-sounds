// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Pitch Delay";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Every repeat is shifted again: stairs of fifths, falling octaves, or a slow detune. Made for single notes: chords grow rough, more so with every repeat; the Chord Shifter before a delay moves them cleanly.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.pitch_delay";
// Over the limit of its class: the repeats are shifted by the splicing of the pitch class, whose limit is 15.
// Without its search the sound costs 7.1 %, and a steady note flutters as loud as itself.
declare helix_test "cycles=10";
declare tags "delay,pitch,ambient,sync";

fx = library("fx_pitch.lib");
time = fx.timeK(11, 430); fb = hslider("[12]Feedback[style:knob][unit:%][tooltip:Number of repeats]", 50, 0, 90, 1) * 0.01;
semi = hslider("[13]Interval[style:knob][unit:st][tooltip:Shift per repeat in semitones]", 7, -12, 12, 1);
cents = hslider("[14]Fine[style:knob][unit:ct][tooltip:Shift per repeat in cents]", 0, -50, 50, 1);
hc = fx.highcutK(21, 6); lc = fx.lowcutK(22, 120);
sync = fx.syncMenu(23);
first1 = checkbox("[24]Plain First[tooltip:The first repeat keeps its pitch]");

r = fx.xp2((semi + 0.01 * cents) * (1.0 / 12.0));
d = fx.motor(80, fx.timeS(sync, time));
// without an interval the shifter steps aside; with one, its head is about 600 samples late
still = fx.smoms(15, float(abs(semi + 0.01 * cents) < 0.005));
shifted(x) = fx.mix(fx.pshift(fx.splicelagn(4, 0, u), r, u), u, still) : fx.colour(hc, lc)
  with { u = fx.dll(fx.LINE, max(8.0, d - 600.0 * (1.0 - still)), x); };
g = fx.smo(fb); k = fx.smo(first1);
// "Climbing echoes": each echo has another pitch than the one before it.
// Plain First: the plain repeat goes into the loop instead of the sound itself
line(x) = loop ~ _ : \(y).(fx.mix(y, plain + g * y, k))
  with { plain = fx.dll(fx.LINE, d, x) : fx.colour(hc, lc); loop(y) = fx.bound2(fx.mix(x, plain, k) + g * y) : shifted; };
process = fx.insert1(32, 0, (line <: _, _));
