# Time, modulation, pitch, filter and utility effects

The families this part of the library covers. One row is one sound: `library/<class>/<file>.dsp` with
its presets beside it. The names are our own. *Source* is what the design follows; "own" means that it
is put together from standard building blocks without a particular model. The blocks and their
references are in `library/lib/fx_*.lib`. All code is original; no third-party code is used.

*DSP* is what one instance costs, in percent of one DSP at the worst block, as `soundc build` measures it;
`library/test/cost.py` holds the limit of each class, and a sound over it declares its own with the reason.
The methods and papers are also listed in `docs/third-party.md`.

## Modulation

| file | family | source | DSP |
|---|---|---|---|
| `classic_chorus` | one moving line per side | J. Dattorro, "Effect Design, Part 2", JAES 45(10), 1997 | 2.8 |
| `bucket_chorus` | chorus with the band limits and noise bend of a bucket brigade | C. Raffel, J. O. Smith, DAFx 2010 | 3.7 |
| `string_ensemble` | three lines, slow and fast motion | published circuits of string machines | 3.1 |
| `still_chorus` | fixed wideners with crossed sides, no audible sweep | published circuit descriptions | 2.4 |
| `eight_voice_chorus` | eight detuned voices across the field | own | 4.8 |
| `drift_chorus` | random instead of periodic motion | own | 3.5 |
| `classic_flanger` | short line with feedback of either sign | J. Dattorro, as above | 5.0 |
| `tape_flanger` | two machines that cross each other, through zero | own, after the studio practice | 3.7 |
| `touch_flanger` | flanger swept by picking | own | 3.5 |
| `four_stage_phaser` | four allpass stages, one knob | F. Eichas et al., DAFx 2014 | 3.8 |
| `stage_phaser` | 2 to 12 stages with feedback and centre | J. O. Smith, "Physical Audio Signal Processing" | 8.3 |
| `barber_phaser` | notches that rise or fall for ever | F. Esqueda, V. Valimaki, J. Parker, DAFx 2015 | 5.6 |
| `lamp_phaser` | four unequal stages, lamp and photocells | published circuit analyses | 3.5 |
| `rotary_speaker` | horn and drum with Doppler, two speeds and their inertia | J. O. Smith et al., DAFx 2002 | 4.7 |
| `bias_tremolo` | tremolo that also bends the valve's curve | published amplifier circuits | 1.0 |
| `optical_tremolo` | tremolo of a lamp and a slow cell | published circuit analyses | 0.8 |
| `harmonic_tremolo` | lows and highs in turn | published amplifier circuits | 1.3 |
| `pattern_tremolo` | a gate in rhythm | own | 1.2 |
| `auto_pan` | left and right in turn, with Doppler | own | 2.4 |
| `ring_modulator` | product with an oscillator | textbook | 2.0 |
| `frequency_shifter` | single sideband, with feedback | S. Disch, U. Zölzer, DAFx 1999 | 4.1 |
| `pitch_vibrato` | vibrato that rises after the note | textbook | 3.6 |
| `scanner_vibrato` | a wheel over the taps of a line, alone or with the direct sound | published organ circuits | 3.3 |
| `loose_doubler` | other players: every note late by a time of its own | own | 5.9 |
| `touch_phaser` | notches moved by picking | own | 3.3 |
| `touch_tremolo` | speed and depth follow the playing | own | 1.7 |
| `bit_crusher` | fewer bits, a lower and moving sample rate | textbook | 2.7 |

## Delay

| file | family | source | DSP |
|---|---|---|---|
| `digital_delay` | plain repeats that can step back while you play | textbook | 5.1 |
| `tape_echo` | speed variation, record bend, head bump, all in the loop | published tape-echo analyses | 5.4 |
| `three_head_echo` | three heads and their combinations | same | 5.6 |
| `bucket_delay` | clocked analog line | C. Raffel, J. O. Smith, DAFx 2010 | 3.8 |
| `ping_pong_delay` | repeats cross the field, with swing | textbook | 4.8 |
| `dual_delay` | two times in a ratio, crossed feedback | own | 5.1 |
| `rhythm_taps` | six patterns of four taps | own | 5.6 |
| `reverse_delay` | backward pieces | own | 3.2 |
| `chorus_delay` | modulated repeats | own | 5.6 |
| `swell_delay` | volume swells into the repeats | own | 5.3 |
| `pitch_delay` | every repeat moves by an interval | rotating-head shifter, M. Puckette, 2007 | 9.6 |
| `filter_delay` | a moving filter in the loop | own | 5.6 |
| `lofi_delay` | low sample rate and coarse steps | own | 4.4 |
| `smear_delay` | repeats that dissolve | Schroeder allpasses in the loop | 5.7 |
| `hold_delay` | holds a phrase, with overdub | own | 4.7 |
| `pulse_delay` | repeats chopped by a tremolo in time | own | 3.8 |
| `glass_grains` | shifted grains, forward or backward | rotating-head shifter | 5.5 |
| `grain_cloud` | grains picked at random from the last seconds, in and out of pitch | C. Roads, "Microsound", 2001 | 8.4 |
| `stutter` | the last moment again and again, by a switch or in time | own | 3.7 |

## Reverb

| file | family | source | DSP |
|---|---|---|---|
| `room` | image-source reflections and a feedback delay network | J. B. Allen, D. A. Berkley, 1979; J.-M. Jot, A. Chaigne, 1991 | 18.9 |
| `hall` | the same, larger; can step back while you play | same | 21.7 |
| `chamber` | two diffusers a side before a network of eight long lines | M. R. Schroeder, 1962; J.-M. Jot, A. Chaigne, 1991 | 18.4 |
| `cathedral` | the network of the hall behind a slow onset | J.-M. Jot, A. Chaigne, 1991 | 19.7 |
| `tiled_room` | a small network and the flutter between two walls | same | 19.5 |
| `plate` | figure-eight tank | J. Dattorro, JAES 45(9), 1997 | 17.1 |
| `spring` | dispersive springs with drive and drip | V. Valimaki, J. Parker, J. S. Abel, 2010 | 14.7 |
| `ambience` | reflections without a tail | own | 11.0 |
| `cloud` | endless ring of moving allpasses | W. G. Gardner, 1998 | 16.5 |
| `shimmer` | shifted by one interval per side on every pass | own network with shifters | 21.8 |
| `bloom` | a tail that swells in | own | 15.3 |
| `gated_reverb` | a dense tail that is cut off | own | 16.8 |
| `irverb` | any recorded room, up to 3 s, or a built-in hall | W. G. Gardner, JAES 43(3), 1995; F. Wefers, 2015 | 20.3 |
| `reverse_reverb` | rising taps through diffusers | own | 15.6 |
| `choir_reverb` | vowels in the tail | formants of G. E. Peterson, H. L. Barney, 1952 | 20.6 |
| `lofi_reverb` | early digital room | M. R. Schroeder, 1962 | 14.0 |
| `echo_room` | tape repeats into a room | own | 18.2 |
| `freeze_reverb` | holds a chord as a pad | own network without loss | 16.7 |

The figure of `irverb` is what `soundc build` plays, 60,962 cycles. Its dearest block is 61,417, when a response is
taken away while it is still being read. The wait for the memory that the FIR accelerator reads at the same time comes
on top: 4,124 cycles, two for each of 2,062 words in a block (ADSP-21469 Programming Reference rev. 2.4, pages 7-20 and
7-21; Hardware Reference rev. 1.1, pages 7-33, 7-34 and 7-42). That is reckoned, not measured, and not a strict bound:
that a word never costs more is our conclusion from these pages, and an accelerator run that starts late, other
transfers in the same memory and the waits for instructions are left out. Together 65,541 of the 66,000 that a reverb may take.

A change of Size can be heard while a sound is ringing. `tiled_room` and `lofi_reverb` dip for 16 ms to take the new
size, every 100 ms for as long as the knob moves. In the other rooms the tail glides in pitch instead.

## Pitch

| file | family | source | DSP |
|---|---|---|---|
| `analog_octaver` | divided waveform, single notes | published octave-divider circuits | 5.7 |
| `chord_shifter` | two voices for whole chords, the large one (two thirds of a DSP) | J. Laroche, M. Dolson, WASPAA 1999 | 67.9 |
| `octave_stack` | light: octaves up and down for single notes | splicing after S. Roucos, A. Wilgus, ICASSP 1985 | 13.5 |
| `detune` | two copies a few cents apart | rotating-head shifter | 13.2 |
| `scale_harmony` | two voices in a key and scale | same splicing, own tracker | 14.6 |
| `pitch_pedal` | bend by a pedal between two intervals | same | 8.4 |
| `dual_shifter` | two fixed intervals | same | 11.8 |
| `capo` | light: everything up or down | same | 7.7 |
| `twelve_string` | octave and unison strings with strum delay | same | 14.4 |
| `step_shifter` | intervals in a rhythm | same | 9.5 |
| `follow_synth` | an oscillator that follows the string | own tracker, polyBLEP saw (V. Valimaki, A. Huovilainen, 2007) | 3.6 |
| `feedback_sustainer` | a harmonic of the note grows and stays | own tracker | 4.2 |

## Filter

| file | family | source | DSP |
|---|---|---|---|
| `pedal_wah` | foot wah | published analyses of the inductor circuit | 1.8 |
| `auto_wah` | wah by an oscillator, in time | own | 3.7 |
| `touch_wah` | filter opened by picking | own | 3.0 |
| `vowel_filter` | talking formants | G. E. Peterson, H. L. Barney, 1952 | 3.4 |
| `step_filter` | eight positions in a row | own | 3.6 |
| `random_filter` | sample and hold | own | 3.8 |
| `comb_filter` | tuned echo | textbook | 3.9 |
| `ladder_filter` | four-pole synthesizer filter | V. Zavalishin, "The Art of VA Filter Design", 2018 | 3.0 |
| `twin_filter` | wandering window of two filters | own | 3.8 |
| `sweep_knob` | low-pass and high-pass on one knob | own | 2.5 |
| `filter_bank` | eight bands in patterns | own | 3.5 |
| `chord_resonator` | four tuned strings | K. Karplus, A. Strong, 1983 | 3.7 |
| `tracking_filter` | follows the note | own tracker | 3.0 |

## Utility

| file | family | source | DSP |
|---|---|---|---|
| `gain_pan` | level, place, polarity, mono, mute | textbook | 0.5 |
| `stereo_tool` | width, bass to the middle | textbook | 0.8 |
| `stereo_maker` | wide from mono, the sum unchanged | M. R. Schroeder, JAES 6(2), 1958 | 1.0 |
| `band_splitter` | lows to one side, highs to the other | S. H. Linkwitz, JAES 24(1), 1976 | 1.2 |
| `side_delay` | alignment and widening by delay | textbook | 3.4 |
| `input_blend` | two inputs into one, by a pedal | textbook | 0.5 |
| `tone_generator` | test tones, noise, sweep | polyBLEP saw as above | 3.9 |

## Not covered, and why

- Loopers and long samples: they need the engine's memory for recordings, not a sound module.
- Equalisers, dynamics and distortion: `library/eq`, `library/dynamics` and `library/drive`.
