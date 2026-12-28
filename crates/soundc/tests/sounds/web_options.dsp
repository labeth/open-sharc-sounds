// A synth as they are written for the web: the number of voices is in Faust's options.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare options "[midi:on][nvoices:8]";

freq = hslider("freq", 220, 20, 8000, 0.01);
gain = hslider("gain", 0.5, 0, 1, 0.01);
gate = button("gate");
process = os.osc(freq) * gain * en.adsr(0.002, 0.05, 0.7, 0.05, gate) <: _, _;
