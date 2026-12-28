// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Grain Cloud";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Short grains picked at random from the last second, at pitches and places of their own: a haze that hangs behind the notes, or stands still.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.grain_cloud";
// Over the limit of its class: three grains, each reading two samples of external memory at its own place. Two
// would cost 6.4 % and throb by 3 dB, as the power of two overlapping grains is not even.
declare helix_test "cycles=9";
declare tags "delay,granular,ambient,pad";

fx = library("fx_line.lib");
reach = hslider("[11]Reach[style:knob][unit:ms][scale:log][tooltip:How far back the grains are picked]", 500, 20, 1000, 1);
grain = hslider("[12]Grain[style:knob][unit:ms][scale:log][tooltip:Length of a grain]", 140, 20, 300, 1);
shine = hslider("[13]Octaves[style:knob][unit:%][tooltip:Share of the grains an octave up or down]", 25, 0, 100, 1) * 0.01;
blur = hslider("[14]Scatter[style:knob][unit:ct][tooltip:Random tuning of the grains]", 8, 0, 100, 1);
again = hslider("[21]Feedback[style:knob][unit:%][tooltip:Grains of grains]", 35, 0, 85, 1) * 0.01;
spread = hslider("[22]Spread[style:knob][unit:%][tooltip:Grains across the stereo field]", 80, 0, 100, 1) * 0.01;
keep = checkbox("[23]Freeze[hold:1][tooltip:Play first: holds the last second and picks from it]");
tone = fx.toneK(24, 7);

GRAINS = 3; SIZE = 98304;                                         // samples of memory
// where the memory is written; the pen stands still while it is frozen
pen = (+(1 - int(keep > 0.5)) : \(p).(select2(p >= SIZE, p, 0))) ~ _ : max(0) : min(SIZE - 1);
size = fx.ms2s(grain);
// a grain begins at every third of its length, and a new length is taken there
turn = fx.turns(size / GRAINS); since0 = turn : _, !, !, !; way = turn : !, _, !, !;
begins = since0 < 0.5; youngest = (+(int(begins)) : \(k).(select2(k >= GRAINS, k, 0))) ~ _;
cut(p) = int(p) + SIZE * (p < 0.0) : max(0) : min(SIZE - 1);
// (left, right) of grain i, which draws its lot when it begins and keeps it, whatever the controls do
one(i, x) = tap * (1.0 - place), tap * (1.0 + place)
with { older = youngest - i : \(k).(select2(k < 0, k, k + GRAINS)); q = (float(older) + way) / GRAINS; go = (begins & (older == 0)) | fx.first;
  lot(k) = fx.noise(1) @ k;
  octave = select2(abs(lot(1)) < shine, 1.0, select2(lot(2) > 0.0, 0.5, 2.0));
  ratio = fx.hold(go, octave * (1.0 + 0.00058 * blur * lot(3))); run = 1.0 - float(keep > 0.5);
  // how far the grain begins behind the pen: a grain that is faster than the pen must not overtake it
  behind = fx.hold(go, 8.0 + max(0.0, ratio - run) * size + fx.uni(lot(4)) * fx.ms2s(reach));
  since(d) = (+(d) : *(1 - go)) ~ _;                              // sums up while the grain sounds
  p = float(pen) - max(8.0, behind + since(run) - since(1.0) * ratio) : \(v).(v + SIZE * (v < 0.0)) : \(v).(v - SIZE * (v >= SIZE));
  whole = int(p) : max(0) : min(SIZE - 1); f = p - float(whole);
  a = rwtable(SIZE, 0.0, pen, x, whole); b = rwtable(SIZE, 0.0, pen, x, cut(float(whole) + 1.0 - SIZE));
  tap = 0.58 * (a + f * (b - a)) * fx.hann(q); place = fx.smoms(2, fx.hold(go, lot(5)) * spread); };
// "Cloud of pieces": cuts the sound into many small pieces and scatters them in time, left and right.
wet(x) = loop ~ _ : (!, _, _)
with { loop(y) = g * (l + r), l, r
  with { v = x + y : fx.bound2; pair = v <: par(i, GRAINS, one(i)) :> fx.lp2(tone), fx.lp2(tone); l = pair : _, !; r = pair : !, _; };
  g = fx.smo(0.5 * again); };
process = fx.insert1(40, 2.9, wet);
