// SPDX-License-Identifier: GPL-3.0-or-later
// ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
// TRLC-LINKS: REQ-SND-870, REQ-SND-871, REQ-SND-873, REQ-SND-927
// The stepped triangle aliases by design, like the converters it follows; the pulses do not.
// Velocity changes the level only: these chips had no tone control.
declare name "Chip Lead";
declare author "open-helixlt contributors";
declare license "GPL-3.0-or-later";
declare version "1.0.0";
declare description "Pulses, a stepped triangle and fast arpeggios, as in early game consoles";
declare helix_class "synth";
declare helix_module "org.openhelix.synth.chiplead";
declare tags "chip,game,retro,poly";
declare nvoices "4";

in = library("inst.lib");
fx = library("fx_base.lib");

tone = hgroup("[01]Tone", (
    nentry("[01]Wave[style:menu{'Pulse 1/8':0;'Pulse 1/4':1;'Square':2;'Triangle':3}][tooltip:Shape of the oscillator]", 1, 0, 3, 1),
    nentry("[02]Chord[style:menu{'Off':0;'Octave':1;'Major':2;'Minor':3;'Fourth':4}][tooltip:Fast arpeggio over each key]", 0, 0, 4, 1),
    hslider("[03]Speed[style:knob][unit:Hz][tooltip:Steps of the arpeggio per second]", 25, 4, 60, 1),
    hslider("[04]Vibrato[style:knob][unit:cent][tooltip:Vibrato that comes in while a note is held]", 15, 0, 100, 1),
    hslider("[05]Slide In[style:knob][unit:semitones][tooltip:Pitch at the start of a note]", 0, -24, 24, 1)));

// "Beat": the knob for the beat that the steps of a chord keep to.
beat = hgroup("[02]Beat", fx.syncMenu(11));

// "One key": makes the whole tone for a key, from its first moment to its end.
voice(wave, chord, steps_a_second, vib, slide, sync, a, d, s, r) = select2(wave == 3, pulse, steps) * (amp * 0.103 * in.level) : in.dcblock : in.place(0.4)
with {
    speed = fx.syncHz(sync, steps_a_second);
    place = int(3 * in.phase0(in.strike, speed / 3 / in.FS));
    second = in.pick(5, chord, (0, 12, 4, 3, 5));
    third = in.pick(5, chord, (0, 0, 7, 7, 12));
    arp = in.held(in.semi((place == 1) * second + (place == 2) * third));
    late = in.adsr(0.8, 1, 1, 0.1, in.gate);
    bendin = in.adsr(0.0005, 0.09, 0, 0.05, in.gate);
    f = in.pitch * arp * in.held(in.semi(slide * bendin + 0.01 * vib * late * in.lfo(6)));
    pulse = in.vco(1, width, f) with { width = in.pick(4, wave, (0.125, 0.25, 0.5, 0.5)); };
    // Four bits: sixteen levels up and down, the steps softened
    steps = 2 * tri : in.lp1c(9000) with { tri = (floor(16 * in.trip(in.phase(dt), dt, rdt) * 0.5) + 0.5) / 16; dt = in.held(f / in.FS); rdt = in.held(in.FS / f); };
    amp = in.adsr(a, d, s, r, in.gate) * in.vdb(18);
};
process = (tone, beat, in.envelope(1, 600, 6, 60)) : voice;
