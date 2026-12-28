// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Comb Filter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A short tuned echo that rings at one note and its overtones, or at odd overtones only; slow movement turns it into a hollow flanger.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.comb_filter";
// A moving filter puts side bands beside the harmonics: that is no aliasing.
declare helix_test "noalias";
declare tags "filter,comb,resonant,metallic";

fx = library("fx_line.lib");
note = hslider("[11]Note[style:knob][unit:st][tooltip:Semitones above low E (82.4 Hz)]", 12, 0, 48, 0.1);
fback = hslider("[12]Feedback[style:knob][unit:%][tooltip:Length of the ringing; negative keeps odd overtones and sounds an octave lower]", 75, -97, 97, 1) * 0.01;
damp = fx.damp2hz(fx.dampK(13, 35));
depth = hslider("[14]Sweep[style:knob][unit:st][tooltip:Slow movement of the note]", 0, 0, 12, 0.1);
speed = fx.speedK(21, 0.2, 0.02, 8); sync = fx.syncMenu(22);

// samples of a cycle of the note
long = fx.FS / 82.4069 * fx.xp2((fx.smoms(20, note) + fx.lag(depth) * fx.sinp(fx.beat(fx.syncHz(sync, speed)))) * (-1.0 / 12.0));
c = fx.lpc(damp);
// "Ringing tube": a very short echo that goes round so fast that it is heard as a tone.
// the loop's own sample and the delay of its low-pass are taken off the line
comb = fx.echo(fx.dlc(1200, long - 1.0 - (1.0 - c) / c), fx.lp1c(c), fx.lag(fback))
  : fx.hp1(20) : *(fx.lag(fx.db(2.5) * (1.0 - 0.6 * abs(fback))));
process = fx.lifted(60, 0, -4.4, (comb, comb));
