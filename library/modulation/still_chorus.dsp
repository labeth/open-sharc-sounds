// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Still Chorus";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Two delays in opposite motion fed across to the other side with the lows removed: width with hardly any audible sweep.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.still_chorus";
declare tags "chorus,stereo,widener";

fx = library("fx_line.lib");
mode = nentry("[11]Mode[style:radio{'1':0;'2':1;'3':2;'4':3}][tooltip:From subtle to deep]", 1, 0, 3, 1) : int;
cross = hslider("[12]Cross[style:knob][unit:%][tooltip:Inverted feed to the other side]", 70, 0, 100, 1) * 0.01;
tone = hslider("[13]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut of the effect]", 10, 2, 16, 0.1) * 1000.0;
low = hslider("[14]Low Keep[style:knob][unit:Hz][scale:log][tooltip:Bass below this stays in the middle]", 200, 50, 800, 1);

mix = hslider("[15]Mix[style:knob][unit:%][tooltip:How much of the two delays is added; the direct sound always stays]", 55, 0, 100, 1) * 0.01;

rate = select2(mode > 2, 0.25, 0.5);
dep = 0.35 * float(1 + mode + (mode > 2));
l = fx.trip(fx.phasor(rate)) * fx.smo(dep) : fx.lp1(8);
line(s) = fx.lp2(tone) : fx.hp1(low) : fx.dlc(1024, fx.ms2s(7.5 + s * l));
// "Two swaying copies": a copy for each side, and a little of it on the other, turned over.
wet(x, y) = a - c * b, b - c * a with { a = line(1.0, x); b = line(-1.0, y); c = fx.smo(cross); };
process = _, _ <: _, _, wet : add : fx.out2(fx.levelK(16));
// the lines are added to the direct sound, which steps back a little
add(a, b, c, d) = (a + m * c) * g, (b + m * d) * g
  with { m = fx.smo(mix); g = 1.0 - 0.28 * m; };
