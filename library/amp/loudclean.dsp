// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Loud Clean";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Large head with a very stiff power section: stays clean when loud, punchy, strong upper middle";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.loudclean";
declare tags "amp,clean,loud";

gl = library("guitar.lib");

drive = gl.gainKnob(1, 4.5);
bass = gl.bassKnob(2, 4.5);
mid = gl.midKnob(3, 6);
treb = gl.trebleKnob(4, 5.5);
master = gl.masterKnob(5, 6);
level = gl.levelKnob(6);
pres = gl.presenceKnob(7, 5);
sag = gl.sagKnob(8, 1);
norm = hslider("[09]Normal Ch[style:knob][tooltip:Darker channel linked in parallel]", 4, 0, 10, 0.1) / 10;

// "First valve": bends the wave as a valve does, and more so when it is pushed harder.
// Every stage works at half of the swing it could give, so that it stays clean at a hard touch.
v1 = gl.coupleX(12, 0) : gl.gainX(0.5) : gl.triodeX(2, 0.5);
// "Bright channel": one of the two ways through the amplifier, with a volume of its own.
hi = gl.loX(800, 0.7, 1.4) : gl.gainX(0.6 + 22 * gl.taper(drive));
// "Dark channel": one of the two ways through the amplifier, with a volume of its own.
lo = gl.lpX(3200) : gl.gainX(7 * norm * norm);
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder. The tone controls
// are in it.
v2 = gl.coupleX(15, 0.1) : gl.gainX(0.5) : gl.triodeX(2.6, 0.5) : gl.stackLoud(treb, mid, bass);
// "Power amp": the part that drives the speaker. It bends strong notes, and gives way a little when they last.
pa =
    gl.masterX(1.5, master)
    : gl.presenceX(3000, 0.8, 0.9, pres)
    : gl.pushpullX(2 * sag, 0.05, 1.15);
comp = gl.levelled(drive, 12.0, -16.5, -4.2) + gl.mastered(master);
process =
    gl.upX
    : v1 <: (hi, lo)
    : gl.addX
    : v2
    : pa
    : gl.dnX
    : gl.trafo(20, 0.05)
    : gl.load(100, 0.15)
    : gl.out(comp, level);
