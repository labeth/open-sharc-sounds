// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-838
declare name "Touch Tremolo";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A tremolo that listens: hard playing makes it faster or slower, deeper or stiller, as you choose. With Sync it has the speed of the song, but a note that changes the speed also moves it off the beat.";
declare helix_class "modulation";
declare helix_module "org.openhelix.modulation.touch_tremolo";
declare tags "tremolo,dynamic";

fx = library("fx_tone.lib");
speed = fx.speedK(11, 4, 0.3, 14);
depth = hslider("[12]Depth[style:knob][unit:%][tooltip:Depth when you do not play]", 60, 0, 100, 1) * 0.01;
faster = hslider("[13]Touch Speed[style:knob][unit:oct][tooltip:Hard playing speeds it up; negative slows it down]", 1, -3, 3, 0.1);
deeper = hslider("[14]Touch Depth[style:knob][unit:%][tooltip:Hard playing deepens it; negative stills it]", 0, -100, 100, 1) * 0.01;
sens = hslider("[21]Sens[style:knob][unit:dB][tooltip:Raise it until hard notes have the full effect]", 12, -6, 36, 0.5);
rel = hslider("[22]Release[style:knob][unit:ms][scale:log][tooltip:How fast it returns after a note]", 500, 50, 3000, 1);
sync = fx.syncMenu(24);
wave = nentry("[23]Wave[style:menu{'Sine':0;'Triangle':1;'Square':2}][tooltip:Shape of the pulse]", 0, 0, 2, 1) : int;

// "Trembling that follows your hand": makes the sound louder and quieter; how fast and how much depends on
// how hard you play.
wet(x, y) = x * g, y * g
with { e = fx.touch(sens, 8, rel, 0.5 * (x + y));
  hz = fx.smo(fx.syncHz(sync, speed)) * fx.xp2(faster * e) : min(40.0);
  d = fx.clamp(0.0, 1.0, fx.smo(depth) + fx.smo(deeper) * e);
  g = 1.0 - d * fx.uni(fx.lfo(wave, fx.beat(hz))) : fx.lp1(60); };
process = fx.blend(100, 3.5, wet);
