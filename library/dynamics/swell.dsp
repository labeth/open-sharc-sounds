// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-819
declare name "Auto Swell";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Fades every new note in like a volume pedal: violins and pads from a guitar";
declare helix_class "dynamics";
declare helix_module "org.openhelix.dynamics.swell";
declare tags "swell,volume,ambient";
declare helix_test "level=-32:-20";

gl = library("guitar.lib");

rise = hslider("[01]Rise[style:knob][unit:ms][scale:log][tooltip:Time to full level: with long times quick notes stay quiet]", 400, 20, 3000, 10);
sens = hslider("[02]Sensitivity[style:knob][tooltip:How soft a note may be to start a new swell]", 5, 0, 10, 0.1) / 10;
curve = hslider("[03]Curve[style:knob][tooltip:From linear to a late, steep rise]", 5, 0, 10, 0.1) / 10;
level = gl.levelKnob(4);

// A note starts when the envelope jumps over its own slow average. The ramp then runs back to zero, stays
// there for as long as the jump lasts (about 30 ms), and starts again. A pick is noticed after about 3 ms, so
// the sound waits 12 ms and the ramp is closed when the pick arrives.
WAIT = 576;
CLOSING = 1 / 384.0; // per sample: 8 ms from fully open
env(x) = abs(x) : gl.ar(gl.tc(0.0005), gl.tc(0.04));
starts(e) = e > 1.4 * (e : gl.ar(gl.tc(0.03), gl.tc(0.06))) + gl.db(-32 - 30 * sens);
closed(e) = starts(e) | (e < gl.db(-46 - 30 * sens));
ramp(e) = loop ~ _ with {
    loop(r) = select2(closed(e), min(1, r + 1 / (rise * 48)), max(0, r - CLOSING));
};
shape(r) = r * gl.mix(1, r * r, curve);
process(x) = (x @ WAIT) * (env(x) : ramp : shape) : gl.out(0, level);
