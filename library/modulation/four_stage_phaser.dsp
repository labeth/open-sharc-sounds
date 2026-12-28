// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Four Stage Phaser";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The simple warm phaser: four transistor stages, one speed knob, and a switch that adds feedback.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.four_stage_phaser";
declare tags "phaser,vintage,mono";

fx = library("fx_tone.lib");
// Structure after the published circuit analyses of four-stage field-effect-transistor phase
// shifters (e.g. F. Eichas et al., "Physical modeling of a phaser effect", DAFx 2014).
speed = fx.speedK(11, 0.5, 0.05, 8);
resonant = checkbox("[12]Resonant[tooltip:Adds feedback for a sharper sweep]");
depth = hslider("[13]Depth[style:knob][unit:%][tooltip:Range of the sweep]", 80, 0, 100, 1) * 0.01;
warm = hslider("[14]Warmth[style:knob][unit:%][tooltip:Bend of the transistor stages]", 30, 0, 100, 1) * 0.01;
sync = fx.syncMenu(21);

ph = fx.beat(fx.syncHz(sync, speed));
c = fx.apf(fx.sweep(170, fx.smo(depth * 3.6), fx.uni(fx.trip(ph)) : fx.lp1(20)));
g = 1.0 + 3.0 * warm;
st = *(fx.smo(g)) : fx.sat : *(fx.smo(1.0 / g)) : fx.ap1(c) : fx.ap1(c);
// "Moving notches": turns parts of the wave, so that beside the sound itself narrow ranges are missing.
chain = (+ : fx.bound2 : st : st) ~ *(fx.smo(0.55 * resonant));
process = fx.lifted(50, 2.5, 2.2, (chain, chain));
