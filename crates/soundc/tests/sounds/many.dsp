declare name "Many";
declare author "OpenHelix";
declare license "GPL-3.0-or-later";
declare version "1.0";
declare helix_class "utility";
// as many controls as a sound may have; number k adds k + 1 times the input
process = _ <: par(k, 40, *((k + 1) * hslider("p%2k", 0, 0, 1, 0.01))) :> _;
