// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Follow Synth";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "An oscillator pair that follows a single note and its loudness: synth bass and lead from any string, no special pickup needed.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.follow_synth";
declare tags "pitch,synth,mono,tracking";

fx = library("fx_pitch.lib");
wave = hslider("[11]Wave[style:knob][unit:%][tooltip:Saw to square]", 20, 0, 100, 1) * 0.01;
oct = nentry("[12]Octave[style:menu{'-2':-2;'-1':-1;'0':0;'+1':1}][tooltip:Range of the oscillators]", -1, -2, 1, 1);
det = hslider("[13]Detune[style:knob][unit:ct][tooltip:Second oscillator]", 8, 0, 50, 0.1);
cut = hslider("[14]Filter[style:knob][unit:Hz][scale:log][tooltip:Low-pass at rest]", 500, 80, 6000, 1);
envk = hslider("[21]Touch[style:knob][unit:oct][tooltip:Picking opens the filter]", 2.5, 0, 6, 0.1);
res = hslider("[22]Resonance[style:knob][unit:%][tooltip:Peak of the filter]", 35, 0, 100, 1) * 0.01;
gl = hslider("[23]Glide[style:knob][unit:ms][scale:log][tooltip:Slide between notes]", 10, 2, 400, 1);

// "Synthesizer that follows": listens for your note and plays two tones of its own, at its pitch or some
// octaves away.
synth(x) = (osc(1.0) + osc(fx.semis(0.01 * det))) * amp * 1.3
  : fx.svfg(fx.gtanf(f), 1.4 - 1.15 * fx.smo(res)) : _, !, !
with { per = fx.track(x) : _, !; e = fx.env(2, 90, x); heard = float(per > 1.0);
  amp = fx.glide(3, 60, e * (e > 0.003)) * heard;
  hz = min(4000.0, fx.pitchof(per) * ((0.25, 0.5, 1.0, 2.0) : fx.sel(4, int(oct) + 2))) : fx.slid(gl);
  f = fx.sweep(fx.smo(cut), 1.0, envk * min(1.0, 3.0 * e)) : fx.clamp(30.0, 11000.0);
  osc(m) = fx.mix(saw(ph), 0.5 * (saw(ph) - saw(fx.shift(0.5, ph))), fx.smo(wave))
    with { ph = fx.phasor(hz * m); saw(p) = fx.polysaw(p, hz * m / fx.FS); }; };
process = fx.blend1(80, -3.0, (synth <: _, _));
