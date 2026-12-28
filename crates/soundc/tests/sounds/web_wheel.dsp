// The pitch wheel as a factor for the frequency, which rests at 1, and a pedal that the program mixes in
// itself. The outputs are the frequency in kHz while the note sounds, and the gate.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare options "[nvoices:2][midi:on]";

freq = hslider("freq", 440, 20, 20000, 0.01);
wheel = hslider("wheel[midi:pitchwheel]", 1, 0, 3, 0.001);
pedal = hslider("sustain[midi:ctrl 64]", 0, 0, 1, 1);
gate = button("gate") + pedal : min(1);
process = gate * freq * wheel / 1000, gate;
