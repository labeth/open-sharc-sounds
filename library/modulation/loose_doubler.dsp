// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Loose Doubler";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A second and a third player: each of your notes is repeated with a delay of its own, never the same twice, and a little out of tune.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.loose_doubler";
declare tags "doubler,stereo,natural";

fx = library("fx_line.lib");
loose = hslider("[11]Loose[style:knob][unit:ms][tooltip:How far apart the players may be]", 25, 0, 60, 1);
tune = hslider("[12]Tuning[style:knob][unit:ct][tooltip:How far they drift out of tune]", 6, 0, 30, 0.1);
sens = hslider("[13]Sens[style:knob][unit:dB][tooltip:Raise it if soft notes do not count as new ones]", 6, -24, 24, 0.5);
spread = hslider("[14]Spread[style:knob][unit:%][tooltip:Players to the sides]", 100, 0, 100, 1) * 0.01;
tone = fx.toneK(21, 7);

// A player's delay jumps to a new random place with each attack, and the line is back
// from its jump before the repeat of the new note is due.
FLOOR = 12.0;
player(seed, hit, x) = x : fx.hopped(4096, fx.hopin(10, fx.ms2s(FLOOR + loose * u))) : fx.dlc(512, sway) : fx.lp2(tone)
with { u = 0.5 + 0.5 * (fx.noise(seed) : fx.hold(hit));
  // between two random points, 2 a samples apart, the delay moves by up to 3 a f samples a second
  sway = 4.0 + fx.lag(tune) * 6.6 * (1.0 + fx.rndlfo(seed + 5, 1.4)); };
// "Two more players": two copies, each a little late and a little off, as if others play along.
wet(x) = fx.spread2(fx.lag(spread), player(1, hit, x), player(2, hit, x))
  with { on = fx.attack(sens, x); hit = on > on'; };
process = fx.lifted1(40, -2.4, 1.3, wet);
