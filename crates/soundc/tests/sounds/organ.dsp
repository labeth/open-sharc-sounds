// Voices through an effect that shares a control with them.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "keys";
declare nvoices "4";

tone = hslider("Tone", 0.5, 0, 1, 0.01);
gate = button("gate");
meter = hbargraph("Level", 0, 1);
process = gate * tone * os.osc(hslider("freq", 440, 20, 20000, 0.01));
effect = *(tone), (_ <: attach(_, abs : meter));
