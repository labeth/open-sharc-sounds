// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Transient Shaper";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Raises or softens the attack and the sustain of every note, independent of the level";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.transient";
declare tags "transient,attack,sustain";

gl = library("guitar.lib");

at = hslider("[01]Attack[style:knob][tooltip:Gain while a note starts]", 4, -10, 10, 0.1);
su = hslider("[02]Sustain[style:knob][tooltip:Gain while it rings]", 0, -10, 10, 0.1);
time = hslider("[03]Length[style:knob][tooltip:How long the attack phase lasts]", 5, 0, 10, 0.1) / 10;
level = gl.levelKnob(4);
gr(x) = attach(x, x : hbargraph("[90]Change[unit:dB]", -18, 18));
// The difference between a fast and a slow follower in dB is positive during the attack only, whatever
// the level; the slow-decay follower gives the sustain in the same way.
env(x) = x : abs : gl.ar(gl.tc(0.0008), gl.tc(0.03));
fast(x) = env(x) : gl.todb;
// Follows the first envelope, not the signal, so that both agree on a steady tone.
slow(x) = env(x) : gl.ar(gl.tc(0.008 + 0.05 * time), gl.tc(0.0008)) : gl.todb;
long(x) = x : abs : gl.ar(gl.tc(0.0008), gl.tc(0.6)) : gl.todb;
a(x) = min(18, max(0, fast(x) - slow(x)));
s(x) = min(18, max(0, long(x) - fast(x)));
g(x) = at / 10 * a(x) * 1.2 + su / 10 * s(x) * 1.2 : gl.clamp(-18, 18) : gl.lag(gl.tc(0.0007));
process(x) = x * gl.db(gr(g(x)) + level);
