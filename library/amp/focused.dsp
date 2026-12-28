// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Focused Lead";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Tone network before the gain, five-band graphic equaliser after it: tight, singing, focused";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.focused";
declare tags "amp,high gain,lead";

gl = library("guitar.lib")[OS = 4;];

drive = gl.gainKnob(1, 6.5);
bass = hslider("[02]Bass[style:knob][tooltip:Bass in front of the gain: low is tight, high is loose; for weight use the 110 Hz band]", 2, 0, 10, 0.1) / 10;
mid = hslider("[03]Middle[style:knob][tooltip:Middle in front of the gain: changes how the notes distort more than their balance]", 4, 0, 10, 0.1) / 10;
treb = gl.trebleKnob(4, 7);
master = gl.masterKnob(5, 5);
level = gl.levelKnob(6);
g110 = hslider("[08]110 Hz[style:knob][unit:dB][tooltip:Graphic equaliser]", 3, -12, 12, 0.5);
g300 = hslider("[09]300 Hz[style:knob][unit:dB][tooltip:Graphic equaliser]", 0, -12, 12, 0.5);
g800 = hslider("[10]800 Hz[style:knob][unit:dB][tooltip:Graphic equaliser]", -4, -12, 12, 0.5);
g2k = hslider("[11]2.1 kHz[style:knob][unit:dB][tooltip:Graphic equaliser]", 2, -12, 12, 0.5);
g5k = hslider("[12]5.6 kHz[style:knob][unit:dB][tooltip:Graphic equaliser]", 1, -12, 12, 0.5);
pres = gl.presenceKnob(7, 5);

// "First valve": bends the wave as a valve does, and more so when it is pushed harder. The gain is set here.
// The tone controls are in it.
// The bass is taken out before the saturation and returned by the equaliser behind it.
v1 =
    gl.coupleX(12, 0)
    : gl.triodeX(1, 0.5)
    : gl.stackLead(treb, mid, bass)
    : gl.gainX(2 + 22 * gl.taper(drive));
// "Second valve": bends the wave as a valve does, and more so when it is pushed harder.
v2 = gl.stageX(35, 0.3, 2.5, 0.38, 7500);
// "Third valve": bends the wave as a valve does, and more so when it is pushed harder.
v3 = gl.stageX(80, 0.4, 4, 0.7, 6500);
// "Fourth valve": bends the wave as a valve does, and more so when it is pushed harder.
v4 = gl.stageX(50, 0.4, 0.9, 0.25, 9000);
// "Tone controls": bass, middle and treble, each with a range of its own.
// Five bands, each 2.7 times the one before, from the resonance of a closed box to the end of a guitar
// loudspeaker.
eq =
    gl.belldb(110, 0.9, g110)
    : gl.belldb(300, 0.9, g300)
    : gl.belldb(800, 0.9, g800)
    : gl.belldb(2100, 0.9, g2k)
    : gl.belldb(5600, 0.9, g5k);
// "Power amp": the part that drives the speaker. Strong notes are pressed softly.
pa = gl.masterX(1.8, master) : gl.presenceX(3000, 0.8, 1, pres) : gl.softlimX(1.05);
comp = gl.levelled(drive, -5.4, -8.7, -1.1) + gl.mastered(master);
process =
    gl.upX
    : v1
    : v2
    : v3
    : v4
    : gl.dnX
    : eq
    : gl.upX
    : pa
    : gl.dnX
    : gl.trafo(28, 0.1)
    : gl.out(comp, level);
