// Two sounds struck by keys, as constants of the strike's block.
import("stdfaust.lib");
declare author "open-helixlt";
declare license "GPL-3.0-or-later";
declare helix_class "drums";

kick = button("kick[midi:key 36][midi:key 35]");
snare = button("snare[midi:key 38]");
level = hslider("Level[midi:ctrl 7][smooth:0]", 1, 0, 2, 0.01);
process = kick * level, snare;
