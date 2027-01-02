// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Lofi Reverb";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "An early digital room: few lines, a low sample rate and coarse steps, with the metallic ring left in.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.lofi_reverb";
declare tags "reverb,lofi,digital,vintage";

fx = library("fx_reverb.lib");
// Parallel combs and series allpasses: M. R. Schroeder, "Natural sounding artificial
// reverberation", JAES 10(3), 1962.
decay = fx.decayK(11, 1.8, 0.3, 6); size = fx.sizeK(12, 80);
rate = hslider("[13]Rate[style:knob][unit:kHz][scale:log][tooltip:Sample rate of the reverb]", 11, 3, 32, 0.1) * 1000.0;
bits = hslider("[14]Bits[style:knob][unit:bit][tooltip:Resolution]", 9, 5, 14, 0.1);
warp = hslider("[21]Warp[style:knob][unit:%][tooltip:Unsteady pitch]", 20, 0, 100, 1) * 0.01;
lc = fx.revlowK(22, 120); hc = fx.revhighK(23, 6);

tick = fx.phasor(rate) : \(p).(p <= p');
s = fx.dips(size); w = fx.smo(warp * 9.0) * fx.rndlfo(6, 1.4);
comb(n) = fx.echo((s, _ : \(z, g, x).(g * fx.dls(5000, n * z + w, x))), fx.lp1(4500), fx.smo(fx.g60(n * size, decay)));
lv = fx.smoms(100, 0.68 * fx.tailnorm(decay / size));
// companded, so that the end of the tail is not cut off
dac(d) = *(lv) : fx.hold(tick) : fx.compandr(bits) : fx.apd(512, d, 0.6) : fx.apd(256, 131, 0.6);
// "Room on the left": three delays that go round, and coarse steps at the end.
left = _ <: comb(1553), comb(1777), comb(2143) :> dac(347);
// "Room on the right": three others, so that both sides differ.
right = _ <: comb(1621), comb(1867), comb(2027) :> dac(379);
process = fx.insert1(32, 0,
  (fx.lp2(min(15000.0, rate * 0.42)) : fx.hold(tick) <: left, right : fx.cut2(lc, hc)));
