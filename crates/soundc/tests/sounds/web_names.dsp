// Two bands with the same controls: the groups tell them apart, also where each has a group inside.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "eq";

level = hslider("Level", 0.5, 0, 1, 0.01);
trim = vgroup("In", hslider("Trim", 1, 0, 2, 0.01));
band = *(level) * trim;
process = _ <: hgroup("Low", band), hgroup("High", band * hslider("Air", 1, 0, 1, 0.01));
