// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-835
declare name "Feedback Sustainer";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Single notes begin to feed back like in front of a loud amplifier: after a moment a singing harmonic takes over and stays.";
declare helix_class "pitch";
declare helix_module "org.openhelix.pitch.feedback_sustainer";
// Hold goes on for ever, as it should.
declare helix_test "tail=0";
declare tags "feedback,sustain,mono,lead";

fx = library("fx_pitch.lib");
amount = hslider("[11]Feedback[style:knob][unit:%][tooltip:Level of the singing note]", 60, 0, 100, 1) * 0.01;
harm = nentry("[12]Harmonic[style:menu{'Note':1;'Octave':2;'Twelfth':3;'2 Octaves':4;'Third above':5}][tooltip:Which overtone takes over]", 2, 1, 5, 1);
rise = hslider("[13]Rise[style:knob][unit:ms][scale:log][tooltip:Time until it takes over]", 900, 50, 4000, 1);
stay = checkbox("[14]Hold[hold:1][tooltip:Goes on after the string has died; for a foot switch]");
dry = hslider("[15]Direct[style:knob][unit:%][tooltip:Level of the direct sound]", 100, 0, 100, 1) * 0.01;
vib = hslider("[21]Vibrato[style:knob][unit:ct][tooltip:Slow waver of the singing note]", 8, 0, 50, 1);
grit = hslider("[22]Grit[style:knob][unit:%][tooltip:Pure to overdriven]", 30, 0, 100, 1) * 0.01;
sens = hslider("[23]Sens[style:knob][unit:dB][tooltip:Raise it if soft notes do not start it]", 6, -24, 24, 0.5);

// "A tone that goes on": follows your note and holds a tone at its pitch or at one of its overtones, like a
// guitar in front of a loud amplifier.
sing(x) = tone * amp
with { e = fx.env(2, 90, x); sounds = e > 0.003;
  hit = fx.attack(sens, x); begun = hit > hit';
  per = fx.track(x) : _, ! : fx.hold(sounds);
  hz = min(6000.0, fx.pitchof(per) * harm) * fx.xp2(vib / 1200.0 * fx.sinp(fx.phasor(5.2))) : fx.smoms(15);
  // as loud as the note was shortly after its pick, whatever becomes of the string
  loud = fx.hold(begun @ 1440, e);
  grown = fx.smo(fx.hold(sounds, fx.swell(rise, sens, x)));       // a held note stays as loud as it was
  lives = float((sounds | (stay > 0.5)) & (per > 1.0)) : fx.smoms(80);
  amp = loud * lives * grown * fx.smo(0.48 * amount);
  g = 1.0 + 5.0 * grit; tone = fx.sinq(fx.phasor(hz)) * fx.smo(g) : fx.sat : *(fx.smo(1.0 / fx.sat(g))); };
process = fx.direct(dry, (sing <: _, _)) : fx.out2(fx.levelK(16) - 1.0);
