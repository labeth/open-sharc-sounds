// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Low and High Cut";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Stereo high-pass and low-pass with selectable slope and resonance";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.cuts";
declare tags "eq,filter,cut,stereo";

gl = library("guitar.lib");

lo = hslider("[01]Low Cut[style:knob][unit:Hz][scale:log][tooltip:High-pass frequency]", 80, 20, 1000, 1);
hi = hslider("[02]High Cut[style:knob][unit:Hz][scale:log][tooltip:Low-pass frequency]", 10000, 500, 18000, 10);
slope = nentry("[03]Slope[style:menu{'12 dB':0;'24 dB':1}][tooltip:Steepness of both filters]", 1, 0, 1, 1);
res = hslider("[04]Resonance[style:knob][tooltip:Peak at the cut-off frequencies]", 0, 0, 10, 0.1) / 10;
level = hslider("[05]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

// Fourth order Butterworth: Q 0.541 and 1.307; at 12 dB per octave the second section is bypassed.
r = 1 + 3 * res * res;
// "Cut both ends": holds back what is below one limit and what is above another.
ch =
    gl.hpq(lo, qa * r)
    : second(gl.hpq(lo, 1.307))
    : gl.lpq(hi, qa * r)
    : second(gl.lpq(hi, 1.307))
    : *(gl.db(level));
qa = gl.mix(0.707, 0.541, slope);
second(f, x) = select2(slope, x, f(x));
process = ch, ch;
