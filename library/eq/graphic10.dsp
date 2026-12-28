// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-820
declare name "Ten-Band Graphic";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Stereo graphic equaliser with octave bands";
declare helix_class "eq";
declare helix_module "org.openhelix.eq.graphic10";
declare tags "eq,graphic,stereo";

gl = library("guitar.lib");

b0 = hslider("[01]31 Hz[style:knob][unit:dB][tooltip:Band at 31 Hz]", 0, -12, 12, 0.5);
b1 = hslider("[02]63 Hz[style:knob][unit:dB][tooltip:Band at 63 Hz]", 0, -12, 12, 0.5);
b2 = hslider("[03]125 Hz[style:knob][unit:dB][tooltip:Band at 125 Hz]", 0, -12, 12, 0.5);
b3 = hslider("[04]250 Hz[style:knob][unit:dB][tooltip:Band at 250 Hz]", 0, -12, 12, 0.5);
b4 = hslider("[05]500 Hz[style:knob][unit:dB][tooltip:Band at 500 Hz]", 0, -12, 12, 0.5);
b5 = hslider("[06]1 kHz[style:knob][unit:dB][tooltip:Band at 1 kHz]", 0, -12, 12, 0.5);
b6 = hslider("[07]2 kHz[style:knob][unit:dB][tooltip:Band at 2 kHz]", 0, -12, 12, 0.5);
b7 = hslider("[08]4 kHz[style:knob][unit:dB][tooltip:Band at 4 kHz]", 0, -12, 12, 0.5);
b8 = hslider("[09]8 kHz[style:knob][unit:dB][tooltip:Band at 8 kHz]", 0, -12, 12, 0.5);
b9 = hslider("[10]15 kHz[style:knob][unit:dB][tooltip:Band at 15 kHz]", 0, -12, 12, 0.5);
level = hslider("[11]Level[style:knob][unit:dB][tooltip:Output level]", 0, -15, 15, 0.5);

// "Ten bands": ten sliders, each for a range of its own.
ch =
    gl.belldb(31.5, 1.2, b0)
    : gl.belldb(63, 1.2, b1)
    : gl.belldb(125, 1.2, b2)
    : gl.belldb(250, 1.2, b3)
    : gl.belldb(500, 1.2, b4)
    : gl.belldb(1000, 1.2, b5)
    : gl.belldb(2000, 1.2, b6)
    : gl.belldb(4000, 1.2, b7)
    : gl.belldb(8000, 1.2, b8)
    : gl.belldb(15000, 1.2, b9)
    : *(gl.db(level));
process = ch, ch;
