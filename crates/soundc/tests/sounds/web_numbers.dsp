// The pitch as the number of the note, to which the program adds the pitch wheel itself, and the velocity
// from 0 to 127.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare options "[midi:on][nvoices:2]";

key = nentry("key", 60, 0, 127, 1);
velocity = hslider("velocity", 100, 0, 127, 1);
bend = hslider("bend", 0, -48, 48, 0.01);
gate = button("gate");
process = gate * (key + bend) / 100, gate * velocity / 100;
