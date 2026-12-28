// The controls of the notes are number boxes and a switch, and are in two groups, which gives each of
// them two members. The groups' order has one digit, as in Faust's own libraries.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare nvoices "2";

freq = nentry("freq[unit:Hz]", 440, 20, 20000, 1);
gain = nentry("gain", 0.3, 0, 10, 0.01);
gate = checkbox("gate");
osc(x) = hgroup("[0]Tone", x);
env(x) = hgroup("[1]Shape", x);
process = vgroup("Synth", osc(gate * freq / 1000), env(gate * gain * freq / 1000));
