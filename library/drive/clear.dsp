// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Clear Drive";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Uncoloured overdrive with bass cut before and treble cut after the clipping, and three clipping modes";
declare helix_class "drive";
declare helix_module "org.openhelix.drive.clear";
declare tags "overdrive,transparent,low gain";

gl = library("guitar.lib");

drive = gl.driveKnob(1, 4);
bass = hslider("[02]Bass[style:knob][tooltip:Bass into the clipping; lower it as Drive goes up]", 7, 0, 10, 0.1) / 10;
treb = hslider("[03]Treble[style:knob][tooltip:Treble after the clipping]", 7, 0, 10, 0.1) / 10;
level = gl.levelKnob(4);
mode = nentry("[05]Clipping[style:menu{'Smooth':0;'Uneven':1;'Open':2}][tooltip:Smooth is symmetric, Uneven adds even harmonics, Open has twice the headroom]", 0, 0, 2, 1);

lp = 0.5 * (1 + (mode == 2)) * (1 - 0.15 * (mode == 1));
ln = 0.5 * (1 + (mode > 0));
g = 1 + 60 * gl.taper(drive);
clipped = gl.gainX(g) : gl.hpX(gl.span(700, 20, bass)) : gl.asymX(lp, ln);
// "Rough beside clean": adds a pressed copy to the clean sound, so that the notes stay clear.
stage = gl.wiresX <: (clipped, gl.gainX(0.6)) : gl.addX;
comp = gl.levelled(drive, -1.2, -23.2, 9.8);
process = gl.upX : stage : gl.dnX : gl.lp1(gl.span(1100, 16000, treb)) : gl.out(comp, level);
