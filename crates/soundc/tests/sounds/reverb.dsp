// Stereo network with more delay than internal memory holds.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "reverb";

mix = hslider("Mix", 0.3, 0, 1, 0.01);
line(n) = +~(@(n) : *(0.7) : fi.lowpass(1, 4000));
process = par(i, 2, _ <: _, line(4801 + 1700 * i) : *(1 - mix), *(mix) :> _);
