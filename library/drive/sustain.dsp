// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Sustain Fuzz";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Four-stage fuzz with long sustain, a scooped tone control and five sets of component values";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.sustain";
declare tags "fuzz,sustain,wall of sound,doom";

gl = library("guitar.lib")[OS = 4;];

drive = hslider("[01]Sustain[style:knob][tooltip:Gain into the clipping stage]", 6, 0, 10, 0.1) / 10;
tone = hslider("[02]Tone[style:knob][tooltip:Low-pass on the left, high-pass on the right, dip in the middle]", 5, 0, 10, 0.1) / 10;
level = gl.levelKnob(3);
ver = nentry("[04]Voicing[style:menu{'Round':0;'Full':1;'Heavy':2;'Op-Amp':3;'Mid Fill':4}][tooltip:Component values: gain, tone corners and depth of the dip]", 0, 0, 4, 1);
low = hslider("[05]Low End[style:knob][tooltip:Coupling capacitors between the stages]", 5, 0, 10, 0.1) / 10;

// Two identical clipping stages with diodes in the collector feedback; 470 pF there rounds the top.
gv = gl.pick(5, ver, (1.0, 1.35, 0.8, 1.6, 1.0));
fl = gl.pick(5, ver, (330, 290, 230, 400, 720));
fh = gl.pick(5, ver, (1030, 1200, 960, 1100, 720));
hpf = gl.span(160, 25, low);
// "First distortion": makes the sound much stronger and presses its tops. The gain is set here.
s1 = gl.hpX(hpf) : gl.gainX(gv * (4 + 90 * gl.taper(drive))) : gl.softlimX(0.55) : gl.lpX(3400);
// "Second distortion": makes the sound much stronger and presses its tops.
s2 = gl.hpX(hpf) : gl.gainX(12 * gv) : gl.softlimX(0.5) : gl.lpX(6500);
// "Tone": moves between dark and bright, with a dip in the middle.
tilt(x) = (1 - tone) * gl.lp1(fl, x) + tone * gl.hp1(fh, x);
comp = gl.levelled(drive, -10.3, -4.0, 1.8);
process = gl.upX : s1 : s2 : gl.dnX : tilt : gl.out(comp + 6.02, level);
