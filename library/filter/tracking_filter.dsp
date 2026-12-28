// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-840
declare name "Tracking Filter";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "A filter that follows the pitch of a single note: every note keeps the same colour, or just one of its overtones.";
declare helix_class "eq";
declare helix_module "org.openhelix.filter.tracking_filter";
declare tags "filter,pitch,mono,synth";

fx = library("fx_pitch.lib");
harm = hslider("[11]Harmonic[style:knob][unit:x][tooltip:Filter frequency as a multiple of the note]", 3, 0.5, 16, 0.1);
res = hslider("[12]Resonance[style:knob][unit:%][tooltip:Sharpness of the filter]", 65, 0, 100, 1) * 0.01;
type = nentry("[13]Type[style:menu{'Low Pass':0;'Band Pass':1;'High Pass':2}][tooltip:Kind of filter]", 1, 0, 2, 1) : int;
touch = hslider("[14]Touch[style:knob][unit:oct][tooltip:Picking raises the filter]", 0.5, -3, 4, 0.1);
gl = hslider("[21]Glide[style:knob][unit:ms][scale:log][tooltip:Slide to the next note]", 15, 2, 500, 1);

// before the first note is found the filter stands at 200 Hz times the harmonic
note(x) = fx.track(x) : _, ! : \(p).(select2(p > 1.0, 200.0, fx.FS / max(20.0, p))) : fx.smoms(gl);
// "Filter that follows the note": a filter whose limit goes up and down with the pitch you play.
flt(x) = x : fx.svftype(type,
  fx.gtanf(fx.sweep(fx.smo(harm) * note(x), 1.0, fx.smo(touch) * fx.touch(10, 3, 200, x))),
  fx.res2k(0.95 * res)) : *(fx.smo(2.0 * fx.svfeven(type))) : fx.bound2;
process = fx.blend1(100, 2.9, (flt <: _, _));
