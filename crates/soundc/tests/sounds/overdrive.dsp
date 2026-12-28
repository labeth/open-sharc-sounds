// Overdrive: a soft clipper between filters, with a delay line and a meter.
import("stdfaust.lib");
declare name "Test drive";
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "drive";
declare version "1.2";
declare tags " soft, blues ,";

drive = hslider("[00]Drive[unit:dB]", 20, 0, 40, 0.1) : ba.db2linear;
tone = hslider("[01]Tone[unit:Hz][scale:log]", 3000, 500, 8000, 1);
level = hslider("[02]Level[unit:dB]", -6, -40, 6, 0.1) : ba.db2linear;
fat = checkbox("[03]Fat");
meter = hbargraph("[04]Out[unit:dB]", -60, 0);

input = fi.dcblocker : *(drive) : (_ <: _, fi.lowpass(1, 300) : select2(fat));
output = fi.lowpass(2, tone) : *(level * (0.9 + 0.1 * os.osc(1))) : @(1000);
process = input : ma.tanh : output <: attach(_, abs : ba.linear2db : meter);
