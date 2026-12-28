// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-833
declare name "Bloom";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The tail opens after the note: its level follows a slow swell, so chords grow into a pad behind the dry sound.";
declare helix_class "reverb";
declare helix_module "org.openhelix.reverb.bloom";
declare tags "reverb,swell,ambient,pad";

fx = library("fx_reverb.lib");
decay = fx.decayK(11, 5, 1, 16);
rise = hslider("[12]Rise[style:knob][unit:ms][scale:log][tooltip:Time the tail needs to open]", 600, 50, 3000, 1);
sens = hslider("[13]Sens[style:knob][unit:dB][tooltip:Raise it if soft notes do not open it]", 0, -24, 24, 0.5);
damp = fx.dampK(14, 45);
mod = hslider("[21]Mod[style:knob][unit:%][tooltip:Slow movement in the tail]", 50, 0, 100, 1) * 0.01;
lc = fx.revlowK(22, 150); hc = fx.revhighK(23, 6);

// "Tail of the room": eight delays that feed one another until they are too quiet to hear.
tail = fx.tank8(8100, (1693, 1997, 2309, 2657, 3049, 3491, 3989, 4513), 1.15, decay,
  fx.damp2hr(damp), 3000, fx.smo(mod * 28.0), 0.4, 0.7, 1.7);
// "Fade in every note": opens slowly, so that the room comes after the note.
// the swell sits before the tail, so that notes already sounding are not cut when a new one starts
opened = _, _ <: _, _, (+ : fx.swell(rise, sens)) : \(x, y, v).(x * v, y * v);
process = fx.insert(40, 0, (opened : tail : fx.cut2(lc, hc)));
