// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Step Shifter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Shifts the sound through a short pattern of intervals in time: a held note becomes an arpeggio. A light shifter for single notes: for whole chords take the Chord Shifter.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.step_shifter";
declare tags "pitch,sequence,arpeggio,sync";

fx = library("fx_pitch.lib");
track = fx.trackK;
pat = nentry("[11]Pattern[style:menu{'Octaves':0;'Fifths':1;'Major':2;'Minor':3;'Suspended':4;'Fall':5;'Random':6}][tooltip:Four intervals in turn]", 1, 0, 6, 1) : int : max(0) : min(6);
speed = hslider("[12]Speed[style:knob][unit:Hz][scale:log][tooltip:Steps per second]", 5, 0.5, 14, 0.01);
gl = hslider("[13]Glide[style:knob][unit:ms][scale:log][tooltip:Slide between steps]", 4, 1, 200, 1);
gate = hslider("[14]Length[style:knob][unit:%][tooltip:Length of each step]", 100, 20, 100, 1) * 0.01;
sync = fx.syncMenu(21);
tone = hslider("[22]Tone[style:knob][unit:kHz][scale:log][tooltip:High cut of the steps]", 8, 1, 16, 0.1) * 1000.0;

table = waveform{0,12,0,-12, 0,7,12,7, 0,4,7,12, 0,3,7,12, 0,5,7,12, 0,-5,-12,-24};
hz = fx.syncHz(sync, speed); pos = fx.steps(4, hz * 0.25); k = pos : _, !; fr = pos : !, _;
rand = fx.hold(k != k', float(int((fx.noise(9) + 1.0) * 3.99))) * 5.0 - 12.0;      // fourths apart
st = select2(pat > 5, float((table, min(23, pat * 4 + k) : rdtable)), rand) : fx.smoms(gl);
e = fx.glide(2, 8, float((fr < gate) | (gate > 0.99)));
// "Pitch in steps": moves the pitch to another place with each beat.
wet(x) = fx.pshift(fx.splicelag(track, x), fx.xp2(st / 12.0), x) * e : fx.lp2(tone) <: _, _;
process = fx.blend1(70, 1.0, wet);
