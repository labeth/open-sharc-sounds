// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Passive EQ";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Valve-buffered passive equaliser that boosts and cuts the lows at once: weight without mud, air without bite";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.passive";
declare tags "eq,passive,vintage,tube,studio";

gl = library("guitar.lib");

lb = hslider("[01]Low Boost[style:knob][tooltip:Shelf at Low Freq]", 3, 0, 10, 0.1) / 10;
lc = hslider("[02]Low Cut[style:knob][tooltip:Shelf somewhat higher: with Low Boost it leaves a dip above the bass]", 2, 0, 10, 0.1) / 10;
lf = nentry("[03]Low Freq[style:menu{'30 Hz':0;'60 Hz':1;'100 Hz':2;'150 Hz':3}][tooltip:Frequency of both low controls]", 2, 0, 3, 1);
hb = hslider("[04]High Boost[style:knob][tooltip:Bell at High Freq]", 3, 0, 10, 0.1) / 10;
hf = nentry("[05]High Freq[style:menu{'3 kHz':0;'4 kHz':1;'5 kHz':2;'8 kHz':3;'12 kHz':4}][tooltip:Frequency of the high boost]", 2, 0, 4, 1);
bw = hslider("[06]Bandwidth[style:knob][tooltip:Sharp to broad, broad boosts less]", 5, 0, 10, 0.1) / 10;
hc = hslider("[07]High Cut[style:knob][tooltip:Shelf above 10 kHz]", 0, 0, 10, 0.1) / 10;
warm = hslider("[08]Drive[style:knob][tooltip:Level in the valve and transformer stage]", 2, 0, 10, 0.1) / 10;
level = hslider("[09]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

fl = gl.pick(4, lf, (gl.g1(gl.FS, 85), gl.g1(gl.FS, 170), gl.g1(gl.FS, 280), gl.g1(gl.FS, 420)));
flc = gl.pick(4, lf, (gl.g1(gl.FS, 140), gl.g1(gl.FS, 280), gl.g1(gl.FS, 460), gl.g1(gl.FS, 700)));
corner(f) = gl.cut(gl.FS, f);
gh = gl.pick(5, hf, (corner(3000), corner(4000), corner(5000), corner(8000), corner(12000)));
ah = gl.db((15 - 6 * bw) * hb);
kh = 1 / ((2.2 - 1.8 * bw) * sqrt(ah));
// "Bottom": lifts the low part and takes some of it away again, at slightly different places.
low = gl.run1(1, gl.mixs(fl, gl.db(13 * lb), 1)) : gl.run1(1, gl.mixs(flc, gl.db(-15 * lc), 1));
// "Top": lifts a range of the top, and lowers what is above it.
high = gl.run1(2, gl.svfs(gh, kh, 1, kh * (ah - 1), 0)) : gl.lo1(10000, 1, gl.db(-16 * hc));
// "Warmth": bends the wave a little, as valves and a transformer do.
stage =
    gl.upX
    : gl.gainX(1 + 3 * warm)
    : gl.asymX(1.7, 2.3)
    : gl.gainX(1 / (1 + 3 * warm))
    : gl.dnX
    : gl.trafo(9, 0.3 * warm);
process = low : high : stage : gl.out(0, level);
