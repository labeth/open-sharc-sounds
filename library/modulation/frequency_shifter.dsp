// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Frequency Shifter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Moves every partial by the same number of hertz: slow beating at small settings, inharmonic clang at large ones; feedback makes spirals.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.frequency_shifter";
declare tags "shift,endless,inharmonic";

fx = library("fx_line.lib");
coarse = hslider("[11]Shift[style:knob][unit:Hz][tooltip:Coarse shift, up or down]", 0, -1000, 1000, 1);
fine = hslider("[12]Fine[style:knob][unit:Hz][tooltip:Fine shift]", 1.5, -10, 10, 0.01);
fback = hslider("[13]Feedback[style:knob][unit:%][tooltip:Shifts the shifted sound again]", 20, 0, 90, 1) * 0.01;
time = hslider("[14]Delay[style:knob][unit:ms][scale:log][tooltip:Delay in the feedback path]", 12, 1, 80, 0.1);
stereo = checkbox("[21]Opposite[tooltip:Left goes up while right goes down]");

f = fx.smo(coarse + fine);
ph = (+(f / fx.FS) : \(x).(x - floor(x))) ~ _;
shifter = fx.hilbert : fx.ssb(ph);
loop(x) = (+(x * fx.smo(1.0 - 0.5 * fback)) : fx.bound2 : shifter)
  ~ (\(u, d).(u) : fx.dll(4000, fx.smoms(60, fx.ms2s(time)) - 1.0) : fx.lp1(9000)
  : *(fx.smo(fback)));
// "Shift every tone": moves all tones by the same number of swings, so that they no longer fit together.
wet(x) = loop(x) : \(u, d).(u, fx.mix(u, d, fx.smo(stereo)));
process = fx.lifted1(50, 1.0, 2.8, wet);
