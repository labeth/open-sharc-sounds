// Stereo voices into an effect with one input, which gets the sum of both sides.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare options "[nvoices:2]";

gate = button("gate") * (hslider("freq", 440, 20, 20000, 1) > 0);
process = gate * 0.5, gate * 0.25;
effect = *(hslider("Out", 0.5, 0, 1, 0.01));
