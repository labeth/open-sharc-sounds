// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Modern Bass Head";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Clean solid-state bass head with valve colour, compressor and four-band equaliser";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.bassmodern";
declare tags "amp,bass,clean,modern,hi-fi";

gl = library("guitar.lib");

drive = hslider("[01]Valve Drive[style:knob][tooltip:Valve colour in the preamplifier]", 3, 0, 10, 0.1) / 10;
bass = hslider("[02]Bass[style:knob][unit:dB][tooltip:Shelf at 80 Hz]", 0, -15, 15, 0.5);
lm = hslider("[03]Low Mid[style:knob][unit:dB][tooltip:Bell at 300 Hz]", 0, -15, 15, 0.5);
hm = hslider("[04]High Mid[style:knob][unit:dB][tooltip:Bell at 1.2 kHz]", 0, -15, 15, 0.5);
treb = hslider("[05]Treble[style:knob][unit:dB][tooltip:Shelf at 4 kHz]", 0, -15, 15, 0.5);
squash = hslider("[06]Compress[style:knob][tooltip:One-knob compressor in front of the equaliser]", 3, 0, 10, 0.1) / 10;
level = gl.levelKnob(7);

// "First valve": makes the sound much stronger and presses its tops.
v1 = gl.gainX(1 + 9 * drive * drive) : gl.asymX(0.9, 1.5) : gl.gainX(1 / (1 + 6 * drive * drive));
det(x) = abs(x) : gl.ar(gl.tc(0.004), gl.tc(0.14)) : gl.todb;
// "Even out": turns loud notes down, so that all are closer in loudness.
squeeze(x) = x * gl.db(16 * squash * squash - gl.reduct(-14 - 26 * squash, 0.72, 10, det(x)));
// "Tone controls": bass, middle and treble, each with a range of its own.
eq =
    gl.loshelf(80, 0.7, gl.db(bass))
    : gl.belldb(300, 0.8, lm)
    : gl.belldb(1200, 0.8, hm)
    : gl.hishelf(4000, 0.7, gl.db(treb));
comp = gl.levelled(drive, -2.8, -6.5, 5.1);
process =
    gl.hp1(18)
    : squeeze
    : gl.upX
    : v1
    : gl.dnX
    : eq
    : gl.upX
    : gl.gainX(2)
    : gl.softlimX(1.6)
    : gl.dnX
    : gl.out(comp, level);
