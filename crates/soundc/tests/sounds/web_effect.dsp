// Mono voices into a stereo effect that follows another definition on its line; the shape has a local
// definition with the same name.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "synth";
declare options "[nvoices:2]";

shape(g) = g * effect with {
    effect = 0.5;
};
process = shape(button("gate")) * (hslider("freq", 440, 20, 20000, 1) > 0); effect = (_, _) : (*(left), *(right)) with {
    left = vslider("[1]Left", 0.5, 0, 1, 0.01);
    right = vslider("[2]Right", 0.25, 0, 1, 0.01);
};
