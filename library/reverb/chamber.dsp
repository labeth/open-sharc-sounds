// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Echo Chamber";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A bare plastered chamber with a loudspeaker and a microphone: dense from the first moment, smooth and a little dark.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.chamber";
declare tags "reverb,vintage,smooth";

fx = library("fx_reverb.lib");
decay = fx.decayK(11, 1.7, 0.3, 6); size = fx.sizeK(12, 90);
damp = fx.dampK(13, 50); pre = fx.predelayK(14, 18);
dens = hslider("[21]Density[style:knob][unit:%][tooltip:How closely the reflections are packed]", 80, 0, 100, 1) * 0.01;
lc = fx.revlowK(22, 140); hc = fx.revhighK(23, 7);

// packed by two more diffusers a side, before lines that are long enough not to ring on single notes
pack(a, b) = fx.apd(1024, a, g) : fx.apd(512, b, g) with { g = fx.smo(min(1.0, 1.5 * decay) * (0.13 + 0.65 * dens)); };
// "Tail of the room": eight delays that feed one another until they are too quiet to hear.
tail = pack(677, 311), pack(709, 283)
  : fx.tank8(4090, (887, 1049, 1223, 1409, 1609, 1823, 2039, 2267), size,
    max(0.1, decay - 0.08), fx.damp2hr(damp), 2800, 6, 0.6,
    0.35 + 0.35 * dens, 0.9);
process = fx.insert(28, 0, (fx.predelay(pre) : tail : fx.cut2(lc, hc)));
