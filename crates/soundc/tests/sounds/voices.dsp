// Shows what the voice allocator does: the outputs are the sums over the voices of the gate,
// the frequency in kHz while the gate is on, the velocity and the bend.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare nvoices "2";

freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0, 0, 1, 0.01);
bend = hslider("bend", 0, -48, 48, 0.01);
gate = button("gate");
process = gate, gate * freq / 1000, gate * gain, gate * bend;
