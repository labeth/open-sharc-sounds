// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Guitar Graphic";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Seven bands where the guitar lives";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.guitar7";
declare tags "eq,graphic,pedal";

gl = library("guitar.lib");

// From the lowest string to the last peak of a guitar speaker, about 5 kHz, in seven equal steps: a band
// above it would only turn up what no cabinet plays.
b0 = hslider("[01]90 Hz[style:knob][unit:dB][tooltip:Band at 90 Hz]", 0, -12, 12, 0.5);
b1 = hslider("[02]180 Hz[style:knob][unit:dB][tooltip:Band at 180 Hz]", 0, -12, 12, 0.5);
b2 = hslider("[03]350 Hz[style:knob][unit:dB][tooltip:Band at 350 Hz]", 0, -12, 12, 0.5);
b3 = hslider("[04]700 Hz[style:knob][unit:dB][tooltip:Band at 700 Hz]", 0, -12, 12, 0.5);
b4 = hslider("[05]1.3 kHz[style:knob][unit:dB][tooltip:Band at 1.3 kHz]", 0, -12, 12, 0.5);
b5 = hslider("[06]2.6 kHz[style:knob][unit:dB][tooltip:Band at 2.6 kHz]", 0, -12, 12, 0.5);
b6 = hslider("[07]5.2 kHz[style:knob][unit:dB][tooltip:Band at 5.2 kHz]", 0, -12, 12, 0.5);
level = hslider("[08]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

// "Seven bands": seven sliders, each for a range of its own.
ch =
    gl.belldb(90, 1.1, b0)
    : gl.belldb(180, 1.1, b1)
    : gl.belldb(350, 1.1, b2)
    : gl.belldb(700, 1.1, b3)
    : gl.belldb(1300, 1.1, b4)
    : gl.belldb(2600, 1.1, b5)
    : gl.belldb(5200, 1.1, b6)
    : *(gl.db(level));
process = ch;
