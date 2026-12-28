// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Console EQ";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Three-band desk equaliser with inductor-style middle and a driven input stage";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.console";
declare tags "eq,console,vintage";

gl = library("guitar.lib");

lo = hslider("[01]Low[style:knob][unit:dB][tooltip:Low shelf]", 0, -16, 16, 0.5);
mid = hslider("[02]Middle[style:knob][unit:dB][tooltip:Bell at Mid Freq]", 0, -16, 16, 0.5);
hi = hslider("[03]High[style:knob][unit:dB][tooltip:Shelf at 9 kHz]", 0, -16, 16, 0.5);
midf = nentry("[04]Mid Freq[style:menu{'300 Hz':0;'600 Hz':1;'1.2 kHz':2;'2.4 kHz':3;'4.2 kHz':4;'6.5 kHz':5}][tooltip:Centre of the middle band]", 2, 0, 5, 1);
lof = nentry("[05]Low Freq[style:menu{'40 Hz':0;'80 Hz':1;'160 Hz':2;'320 Hz':3}][tooltip:Corner of the low shelf]", 1, 0, 3, 1);
hpf = nentry("[06]High-Pass[style:menu{'Off':0;'35 Hz':1;'75 Hz':2;'140 Hz':3;'250 Hz':4}][tooltip:18 dB per octave]", 0, 0, 4, 1);
drv = hslider("[07]Drive[style:knob][tooltip:Input transformer and transistor stage]", 2, 0, 10, 0.1) / 10;
level = hslider("[08]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

// The frequencies follow the strings. Middle: box, body, bite, pick, edge and string noise, an octave apart
// where the notes are and closer above. Low: the lowest string of a bass (41 Hz), of a guitar (82 Hz), and
// one and two octaves up. High-pass: just under those two strings, then for thinning out chords.
c(f) = gl.cut(gl.FS, f);
gm = gl.pick(6, midf, (c(300), c(600), c(1200), c(2400), c(4200), c(6500)));
glo = gl.pick(4, lof, (c(40), c(80), c(160), c(320)));
gh = gl.pick(5, hpf, (c(8), c(35), c(75), c(140), c(250)));
am = gl.db(mid);
km = 1 / (0.9 * sqrt(am));
rl = sqrt(gl.db(lo));
// "Low cut": holds back everything below its limit.
hp = gl.run1(2, gl.svfs(gh, 1, 1, -1, -1)) : gl.run1(1, gl.hps(gh / (1 + gh)));
// "Bottom": makes the low part louder or quieter.
// The low shelf overshoots a little at its corner, as the inductor-capacitor network does.
low = gl.run1(2, gl.svfs(glo / sqrt(rl), 1.05, 1, (rl - 1) * 1.05, rl * rl - 1));
// "Middle": makes a range in the middle louder or quieter.
midb = gl.run1(2, gl.svfs(gm, km, 1, km * (am - 1), 0));
g = 1 + 5 * drv * drv;
// "Warmth of the desk": a transformer and a stage that bend the wave a little when they are pushed.
stage = *(g) : gl.trafo(12, 0.5 * drv) : gl.upX : gl.asymX(1.8, 2.2) : gl.dnX : *(1 / g);
process = stage : hp : low : midb : gl.lo1(9000, 1, gl.db(hi)) : gl.out(0, level);
