// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Plate";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The well-known figure-eight tank of allpasses and delays: bright, dense at once, no early echoes.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.plate";
declare tags "reverb,plate,vintage,bright";

fx = library("fx_reverb.lib");
// J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", JAES 45(9), 1997.
// Lengths scaled from 29761 Hz to 48 kHz.
decay = fx.decayK(11, 2.0, 0.6, 12);
damp = fx.dampK(12, 25); pre = fx.predelayK(13, 10);
mod = hslider("[14]Mod[style:knob][unit:%][tooltip:Movement in the tank]", 40, 0, 100, 1) * 0.01;
lc = fx.revlowK(21, 120); hc = fx.revhighK(22, 12);
diff = hslider("[23]Diffusion[style:knob][unit:%][tooltip:Smoothness of the attack]", 100, 0, 100, 1) * 0.01;

// The two halves together are 38 200 samples long; the loss for 60 dB is spread over 4 passes.
g = fx.smo(fx.g60(9550.0, decay - 0.2));                         // the allpasses ring on for 0.2 s
gd = fx.smo(min(0.35, 0.2 * decay));                             // less so in a short decay
hdamp = fx.lpc(16000.0 * pow(0.06, damp));
i1 = fx.smo(0.75 * diff); i2 = fx.smo(0.625 * diff);
// "Smear it": six short loops in a row, which spread every click over a moment.
// two more diffusers than published close the gaps of the first moments at 48 kHz
inp = fx.apd(128, 71, i1) : fx.apd(256, 131, i1) : fx.apd(256, 229, i1) : fx.apd(256, 173, i1) : fx.apd(1024, 611, i2) : fx.apd(512, 447, i2);
ex = fx.smo(mod * 26.0); ph = fx.phasor(0.9);
// "Ring of the plate": two long delays that feed each other, as a sheet of steel rings.
tank(x) = loop ~ (_, _) : (!, !, _, _)
with {
  loop(fa, fb) = a4 * g, b4 * g, l, r
  with {
    a1 = x + fb : fx.apm(1200, 1084.0 + ex * fx.sinp(ph), -0.7);
    a3 = a1 @ 7182 : fx.lp1c(hdamp) : *(g) : fx.apd(4096, 2903, gd); a4 = a3 @ 5999;
    b1 = x + fa : fx.apm(1600, 1464.0 + ex * fx.sinp(fx.shift(0.25, ph)), -0.7);
    b3 = b1 @ 6801 : fx.lp1c(hdamp) : *(g) : fx.apd(6000, 4283, gd); b4 = b3 @ 5101;
    l = 0.6 * (b1 @ 429 + b1 @ 4797 - b3 @ 3085 + b3 @ 3219 - a1 @ 3210 - a3 @ 301 - a3 @ 1719);
    r = 0.6 * (a1 @ 569 + a1 @ 5850 - a3 @ 1981 + a3 @ 4311 - b1 @ 3405 - b3 @ 540 - b3 @ 195);
  };
};
lv = fx.smo(1.2 * fx.tailnorm(decay));
process = fx.insert1(28, 0, (fx.predelay1(pre) : inp : tank : *(lv), *(lv) : fx.cut2(lc, hc)));
