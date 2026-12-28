// A table and a delay for each side, all in external memory.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "delay";

ramp = rdtable(5000, float(ba.time) / 5000, ba.time & 4095);
process = *(ramp), *(ramp) : @(4801), @(4801);
