// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Percussive High Gain";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Ultra-tight modern head for eight strings: fast, dry attack, built-in gate and grind control";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.percussive";
declare tags "amp,high gain,metal,modern,djent";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 5);
bass = gl.bassKnob(2, 4.5);
mid = gl.midKnob(3, 6);
treb = gl.trebleKnob(4, 5.5);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
tight = hslider("[07]Tight[style:knob][tooltip:Bass cut before the first saturating stage]", 6, 0, 10, 0.1) / 10;
grind = hslider("[08]Grind[style:knob][tooltip:Bite around 1.6 kHz before the saturation]", 5, 0, 10, 0.1) / 10;
gate = hslider("[10]Gate[style:knob][unit:dB][tooltip:Level under which the amplifier is closed off; -80 is off]", -62, -80, -30, 1);
pres = gl.presenceKnob(9, 5);

front = gl.hpq(gl.span(50, 220, tight), 0.8) : gl.bell(1600, 0.7, 1 + 2 * grind);
v1 = gl.triodeX(1, 0.45) : gl.gainX(5 + 90 * gl.taper(drive));
v2 = gl.stageX(120, 0.1, 4.5, 0.6, 8000);
v3 = gl.stageX(100, 0.1, 3.5, 0.5, 7000) : gl.stackModern(treb, mid, bass);
pa = gl.masterX(0.7, master) : gl.presenceX(3800, 0.7, 1.2, pres) : gl.softlimX(1.1);
comp = gl.levelled(drive, -12.0, -6.6, 1.4) + gl.mastered(master);
voice = front : gl.upX : v1 : v2 : v3 : pa : gl.dnX : gl.bell(80, 0.9, 1.6);
process(x) = voice(x) * gl.gate(gate, 0.03, x) : gl.out(comp, level);
