// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Freeze Reverb";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Catches a chord and holds it as a still pad while you play on top.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.freeze_reverb";
declare tags "reverb,freeze,pad,ambient";

fx = library("fx_reverb.lib");
decay = fx.decayK(11, 4, 0.8, 20);
frz = checkbox("[12]Freeze[hold:1][tooltip:Play first: holds the tail; new notes stay dry]");
padk = hslider("[13]Pad Level[style:knob][unit:dB][tooltip:Level of the held sound]", 0, -24, 6, 0.1);
dark = hslider("[14]Pad Tone[style:knob][unit:kHz][scale:log][tooltip:Treble of the held sound]", 5, 0.5, 16, 0.1) * 1000.0;
damp = fx.dampK(21, 40); hc = fx.revhighK(22, 8);
feed = hslider("[23]Feed[style:knob][unit:%][tooltip:Lets new notes into the held sound; when it is full the older ones make room]", 0, 0, 100, 1) * 0.01;

f = fx.smoms(25, float(frz));
hr = fx.damp2hr(damp);
// Whole-sample lines: while frozen the network loses nothing but rounding.
line(d) = fx.dli(8000, d - 1)
  <: fx.mix(fx.loss(fx.lpc(3000.0), fx.smo(fx.g60(d, decay)), fx.smo(fx.g60(d, decay * hr))),
  *(0.99999), f);
// "Mix the eight": mixes the eight delays, so that each feeds all the others.
// A held sound that is fed has a level at which it is full: 6 dB over the one at Freeze, or -20 dBFS if that is more. Above
// it every pass loses the more the louder it is, all lines alike, so that nothing is bent: new notes fade the old ones.
// The mix keeps the sum of the squares; an output has an eighth of it.
turn = fx.mix8, (par(i, 8, fx.sq) :> room) : \(a, b, c, d, e, g, h, k, w).(a * w, b * w, c * w, d * w, e * w, g * w, h * w, k * w);
room(e) = 1.0 - f * min(1.0, 20.0 * feed) * fx.clamp(0.0, 0.3, 0.12 * (s / full - 1.0))
with { s = fx.smoms(60, e); full = max(0.1 / (lv * lv), 4.0 * fx.hold((frz > 0) & (frz' < 1), s)); };
// "Eight delays": eight long delays. What comes out of them goes in again.
net = fx.bus(16) :> par(i, 8, line(fx.take(i, (1723, 1999, 2311, 2663, 3067, 3527, 4021, 4603))));
// "Way in": closes while the sound is held, and smears what comes in.
inp(i) = *(1.0 - f * (1.0 - 0.25 * fx.smo(feed))) : fx.diff4(i, 0.68);
lv = fx.smo(1.25 * fx.tailnorm(decay)); pl = fx.smo(fx.db(padk));
// movement after the network, so that a frozen pad is not static
l1 = fx.sinp(fx.phasor(0.31));
// "Way out": makes the held sound darker and lets it move a little.
post(s) = *(lv) <: fx.mix(_, fx.lp1(dark) : *(pl), f) : fx.dlc(256, 40.0 + 30.0 * s * l1);
process = fx.insert(36, -1.0,
  (inp(0), inp(1) : fx.split8 : net ~ (fx.bus(8) <: turn) : fx.join8 : post(1.0), post(-1.0)
  : fx.cut2(90, hc)));
