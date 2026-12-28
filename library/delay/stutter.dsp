// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-832
declare name "Stutter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Catches the last moment and repeats it while you hold the switch, or by itself in time with the song.";
declare helix_class "delay";
declare helix_module "org.openhelix.delay.stutter";
declare tags "delay,repeat,glitch,sync";

fx = library("fx_line.lib");
hold = checkbox("[11]Stutter[tooltip:Repeats the last slice while on; for a foot switch]");
slice = hslider("[12]Slice[style:knob][unit:ms][scale:log][tooltip:Length of what is repeated]", 125, 20, 1000, 1);
auto = nentry("[13]Auto[style:menu{'Off':0;'1 of 2':1;'1 of 4':2;'1 of 8':3}][tooltip:Repeats by itself in one of so many bars of repeats]", 0, 0, 3, 1) : int;
count = hslider("[14]Repeats[style:knob][unit:x][tooltip:Slices in a bar for Auto]", 4, 2, 16, 1);
fade = hslider("[21]Fade[style:knob][unit:dB][tooltip:Each repeat is softer by this]", 0, 0, 12, 0.1);
under = hslider("[22]Under[style:knob][unit:%][tooltip:Your playing under the repeats]", 0, 0, 100, 1) * 0.01;
sync = fx.syncMenu(23);

long = float(fx.whole(fx.ms2s(fx.syncMs(sync, slice, 1000.0))));
bar = int(long * count); bars = bar * (1 << auto);                // samples; the last of so many bars repeats
place = (+(1) : \(n).(select2(n >= bars, n, 0))) ~ _;
self = (auto > 0) & (place >= bars - bar);
go = (hold > 0.5) | self;
on = go | (go @ 480);                                            // the slice goes on while it fades out
size = fx.hold((on == 0) | fx.first, long);                      // a slice keeps its length while it repeats
// samples since the slice began, and a gain that joins its end to its beginning
at = loop ~ _ with { loop(n) = select2(on & (n < size - 1.0), 0.0, n + 1.0); };
seam = min(1.0, min(at, size - at) / 144.0);
fall = fx.db(0.0 - fade);
caught(x) = (\(y).(select2(on, x, fall * y))) ~ fx.dli(49000, size - 1.0);
// "Stutter": catches a short piece of what you play and repeats it.
side(x) = fx.mix(x, caught(x) * seam + x * under, fx.smoms(2, float(go)));
process = side, side : fx.out2(fx.levelK(16));
