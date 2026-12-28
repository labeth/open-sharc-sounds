// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-805, REQ-SND-806, REQ-SND-810
declare name "Acoustic Preamp";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Preamplifier for piezo pickups: tames the quack, adds a wooden body, notch against feedback";
declare helix_class "amp";
declare helix_module "org.openhelix.amp.acoustic";
declare tags "amp,acoustic,preamp,piezo";

gl = library("guitar.lib");

body = hslider("[01]Body[style:knob][tooltip:Synthetic body resonances under the pickup signal]", 5, 0, 10, 0.1) / 10;
quack = hslider("[02]De-Quack[style:knob][tooltip:Softens hard attacks of the piezo in the upper middle]", 4, 0, 10, 0.1) / 10;
bass = hslider("[03]Bass[style:knob][unit:dB][tooltip:Shelf at 120 Hz]", 0, -12, 12, 0.5);
mid = hslider("[04]Middle[style:knob][unit:dB][tooltip:Bell at 900 Hz]", -2, -12, 12, 0.5);
treb = hslider("[05]Treble[style:knob][unit:dB][tooltip:Shelf at 5 kHz]", 0, -12, 12, 0.5);
level = gl.levelKnob(6);
notch = hslider("[07]Notch[style:knob][tooltip:Depth of the feedback notch]", 0, 0, 10, 0.1) / 10;
notchf = hslider("[08]Notch Freq[style:knob][unit:Hz][scale:log][tooltip:Frequency of the feedback notch]", 180, 60, 500, 1);

// Air resonance, top plate and two higher plate modes of a dreadnought-size body. With bpq, not mode: that form
// hangs on the last bit of its coefficients at frequencies this low.
res(f, q, g) = gl.bpq(f, q) * g;
// "Wooden body": adds the tones at which the body of a guitar rings along.
wood = _ <: res(98, 6, 1.4), res(196, 7, 1.1), res(262, 9, -0.6),
    res(395, 8, 0.7), res(560, 9, -0.45) :> _;
// "Softer attack": holds back the hard part of a loud pick, only while it sounds.
// The piezo is hardest between 1.5 and 5 kHz on loud attacks: reduce that band when it jumps.
soft(x) = x - b * g with {
    b = gl.bpq(2800, 0.7, x);
    e = abs(b) : gl.ar(gl.tc(0.0008), gl.tc(0.06));
    g = quack * 1.1 * e / (e + 0.02);
};
process =
    gl.hpq(45, 0.7)
    : soft
    : (_ <: _, wood * body :> _)
    : gl.loshelf(120, 0.7, gl.db(bass))
    : gl.belldb(900, 0.7, mid)
    : gl.hishelf(5000, 0.7, gl.db(treb))
    : gl.bell(notchf, 5, gl.db(-24 * notch))
    : gl.out(1.0, level);
