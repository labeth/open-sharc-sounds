// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "String Ensemble";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Three delay lines swept 120 degrees apart by a slow and a fast oscillator together, as in string machines of the seventies.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.string_ensemble";
declare tags "chorus,ensemble,vintage";

fx = library("fx_line.lib");
// Three lines a third of a cycle apart, two oscillators each: the published structure of the
// ensemble circuits in string machines.
slow = hslider("[11]Slow Rate[style:knob][unit:Hz][scale:log][tooltip:Rate of the wide sweep]", 0.6, 0.1, 2, 0.01);
sdep = hslider("[12]Slow Depth[style:knob][unit:%][tooltip:Amount of the wide sweep]", 60, 0, 100, 1) * 0.01;
fast = hslider("[13]Fast Rate[style:knob][unit:Hz][tooltip:Rate of the vibrato on top]", 6, 3, 9, 0.1);
fdep = hslider("[14]Fast Depth[style:knob][unit:%][tooltip:Amount of the vibrato on top]", 45, 0, 100, 1) * 0.01;
tone = hslider("[21]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut of the effect]", 8, 2, 16, 0.1) * 1000.0;

ps = fx.phasor(slow); pf = fx.phasor(fast);
as = fx.smo(sdep * 1.6); af = fx.smo(fdep * 0.22);
tap(i, x) = x : fx.dll(512,
  fx.ms2s(5.0 + as * fx.sinp(fx.shift(i / 3.0, ps)) + af * fx.sinp(fx.shift(i / 3.0, pf))));
// "Three swaying copies": three copies whose pitches sway: one left, one right, one in the middle.
wet(x) = 0.75 * (a + 0.7 * c), 0.75 * (b + 0.7 * c)
  with { a = tap(0, x); b = tap(1, x); c = tap(2, x); };
process = fx.lifted1(75, 1.5, 1.9, (wet : fx.lp2(tone), fx.lp2(tone)));
