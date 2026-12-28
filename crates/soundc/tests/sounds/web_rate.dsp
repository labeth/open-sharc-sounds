// The sampling rate of the library, and one that the program asks for itself: two ramps of the pitch.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare options "[nvoices:1]";

rate = fconstant(int fSamplingFreq, <math.h>);
freq = hslider("freq", 440, 20, 20000, 0.01);
gate = button("gate");
ramp(sr) = (+(freq / sr) ~ ma.frac) * gate;
process = ramp(ma.SR), ramp(rate);
