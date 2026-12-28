// Both ways to the pitch and to the velocity in one program, each in its own unit.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare nvoices "2";

freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.5, 0, 1, 0.01);
gate = button("gate");
process = gate * (freq / 1000 + nentry("key", 60, 0, 127, 1)), gate * (gain + nentry("vel", 100, 0, 127, 1));
