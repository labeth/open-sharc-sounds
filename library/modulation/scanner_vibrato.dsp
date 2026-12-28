// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Scanner Vibrato";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "The vibrato of an electric organ: a wheel scans nine taps of a delay line back and forth, alone or beside the direct sound.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.scanner_vibrato";
declare tags "vibrato,chorus,organ,vintage";

fx = library("fx_line.lib");
mode = nentry("[11]Mode[style:menu{'Vibrato 1':0;'Chorus 1':1;'Vibrato 2':2;'Chorus 2':3;'Vibrato 3':4;'Chorus 3':5}][tooltip:Alone or with the direct sound, over a third, two thirds or all of the line]", 5, 0, 5, 1) : int;
speed = fx.speedK(12, 6.9, 2, 10);
drive = hslider("[13]Drive[style:knob][unit:%][tooltip:Valve in front of the line]", 15, 0, 100, 1) * 0.01;
tone = fx.toneK(14, 8);
wide = hslider("[21]Spread[style:knob][unit:%][tooltip:Scan offset between left and right]", 0, 0, 100, 1) * 0.0025;

// The line of the original is a ladder of coils and capacitors, about 1 ms long, that loses a little
// treble at each step. The wheel fades from tap to tap and stands on none: that, not a gliding delay,
// makes the throb.
STEP = 6;                                                         // samples from tap to tap
place(o) = fx.uni(fx.trip(fx.shift(o, fx.phasor(fx.smo(speed))))) * fx.smo(float((mode / 2 : int) + 1) * 8.0 / 3.0);
scan(p, x) = tap(k) + (p - float(k)) * (tap(k + 1) - tap(k)) : fx.lp1c(1.0 / (1.0 + 0.35 * p))
with { k = int(p) : max(0) : min(7); tap(n) = x @ (STEP * n); };
with_dry = fx.smo(float(mode & 1));
part(x, v) = 0.7 * with_dry * x + (1.0 - 0.3 * with_dry) * v;
// "Swaying pitch": moves along a row of short delays, back and forth, which bends the pitch.
wet(x) = x : fx.record(drive) : fx.hp1(20) : fx.lp2(tone) : _ <: scan(place(0.0)), scan(place(fx.smo(wide))) : part(x), part(x);
process = fx.blend1(100, -0.8, wet);
