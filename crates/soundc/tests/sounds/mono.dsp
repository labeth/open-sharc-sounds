// One voice; the outputs are the gate and the frequency in kHz.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare nvoices "1";

freq = hslider("freq", 440, 20, 20000, 0.01);
gate = button("gate");
legato = checkbox("legato");
process = gate, attach(freq / 1000, legato);
