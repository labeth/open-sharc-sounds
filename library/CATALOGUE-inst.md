# Catalogue: synthesisers, keyboards, drum kits, guitar to MIDI

Our own models with our own names, written from published equations; no recording, no measurement of a
product and no vendor data. The one exception is the curves of the grand piano, which are regressions
over a recording in the public domain (docs/third-party.md). **Nobody has listened to these sounds yet**:
what is checked is what a program can measure.

Cost: cycles of the worst block with all voices sounding, of the 300,000 that a block has, and instructions
of code, by `soundc bench` in the simulated ADSP-21469. The limits come from `crates/soundpack/abi/limits.toml`:
210,000 cycles for an instrument, 150,000 for a kit, 234,700 for each part of a grand piano. `test/inst/test_cost.py`
fails above them, and when a sound grows by more than 5 %.

Tests: `test/inst/` plays every sound on the PC. Tuning within 2 cents over five octaves (REQ-SND-870), no
click at release or at a stolen voice (871), a harder touch is brighter (872), aliases 40 dB down at
2 kHz (873), kits play the General MIDI notes 35 to 81 (875), silence after release (876), each instrument has the
traits of its kind (885), each preset plays music of its kind at -23 LUFS within 2 dB, with room for a full hand (886; the first grand
piano is louder), keeps its level in mono (133), no key
is lost beside the others (132), and every control is heard (888). A sound that leaves out one of these on purpose says why
in its header.

## synth

Band-limited steps and corners by a cubic B-spline (V. Välimäki, A. Huovilainen, IEEE SPM 24(2), 2007); ladder
and state-variable filters solved without delay (V. Zavalishin, "The art of VA filter design"); operators
after J. Chowning, JAES 21(7), 1973; formants and moving spectra by windowed harmonics (M. Puckette, AES 1995);
strings after K. Karplus, A. Strong and D. Jaffe, J. Smith, CMJ 7(2), 1983.

| file | name | sound | voices | presets | cost | code |
|---|---|---|---|---|---|---|
| `acid` | Acid Line | One oscillator into a resonant ladder with accent and slide: squelching sequencer lines | 1 | 4 | 26,290 | 2407 |
| `brass` | Brass Poly | Saws whose filter opens like a player's breath: stabs, swells and fanfares | 8 | 4 | 116,390 | 2779 |
| `breathpipe` | Breath Pipe | A blown pipe: air, a soft tone and a chiff at the start | 6 | 4 | 85,260 | 2652 |
| `chiplead` | Chip Lead | Pulses, a stepped triangle and fast arpeggios, as in early game consoles | 4 | 4 | 54,024 | 2628 |
| `choir` | Vocal Choir | Voices from three moving formants, from ah to ee: choirs and singing pads | 6 | 5 | 113,454 | 4363 |
| `filterpluck` | Filter Pluck | Short filtered saws and squares with a snap: sequences and arpeggios | 8 | 4 | 118,630 | 2598 |
| `fmbass` | FM Bass | A two-stage FM voice made for short, tight bass notes | 4 | 4 | 52,331 | 2244 |
| `fmbell` | FM Bell | Two inharmonic sine pairs with long decays: bells, gongs and glass | 12 | 4 | 136,437 | 2239 |
| `fourop` | Four Operator | Four sine operators that modulate each other in eight arrangements: bells, brass, basses, electric pianos | 8 | 6 | 113,786 | 2676 |
| `glasspad` | Glass Pad | Soft sines with a shimmer of high partials that come and go | 8 | 4 | 138,368 | 3748 |
| `guitarsynth` | Guitar Synth | A synthesiser that follows a guitar: no MIDI, play one note at a time | - | 4 | 23,008 | 2257 |
| `ladder` | Ladder Mono | Three oscillators into a four-pole ladder filter with drive and glide: fat basses and leads | 1 | 5 | 31,335 | 2949 |
| `morph` | Morph Wave | A wave that scans through its overtones like a table of spectra, swept by envelope and LFO | 8 | 5 | 115,200 | 2736 |
| `phasebend` | Phase Bend | Cosines read at an uneven speed: hollow, nasal and resonant digital tones | 8 | 4 | 132,350 | 3155 |
| `pluckstring` | Pluck String | A plucked string model from nylon to steel, with body | 6 | 4 | 125,652 | 2386 |
| `rollingbass` | Rolling Bass | Two saws that beat against each other through a moving notch: dark, rolling bass | 1 | 4 | 30,428 | 3195 |
| `sevensaws` | Seven Saws | Seven detuned saws across the stereo picture: wide leads, chords and pads | 6 | 4 | 105,667 | 3003 |
| `stringmachine` | String Machine | Divided saws through a three-phase ensemble: the string keyboards of the seventies | 8 | 4 | 79,035 | 2798 |
| `subbass` | Sub Bass | A deep sine with adjustable warmth and a short click: bass that is felt | 1 | 4 | 21,655 | 2000 |
| `synclead` | Sync Lead | A saw forced back to the start by a lower one: tearing, vocal leads | 1 | 4 | 25,884 | 2628 |
| `twin` | Twin Analogue | Two oscillators with a sub, a resonant filter and two envelopes: the everyday polyphonic synthesiser | 8 | 6 | 132,866 | 2743 |
| `warmpad` | Warm Pad | Slow saws through a gentle filter and an ensemble: a bed under a song | 8 | 4 | 115,565 | 3278 |

`guitarsynth` is an effect (class pitch): it follows a guitar without MIDI.

## keys

Bars, bells and tongues are sums of modes (N. Fletcher, T. Rossing, "The physics of musical instruments");
the electric pianos model the pickup (F. Pfeifle, S. Bader, DAFx-15, DAFx-17).

| file | name | sound | voices | presets | cost | code |
|---|---|---|---|---|---|---|
| `bells` | Bell Keys | Struck bells from celesta to tower: five partials with their own decays | 12 | 4 | 124,872 | 2625 |
| `combo` | Combo Organ | Transistor organ of the beat years: thin, bright tabs and vibrato | 8 | 4 | 114,358 | 2661 |
| `drawbar` | Drawbar Organ | Nine drawbars, percussion and key click through a rotating speaker | 10 | 5 | 131,995 | 3573 |
| `funkstrings` | Funk Strings | Struck strings under two pickups: percussive, nasal, made for sixteenth notes | 6 | 4 | 131,321 | 2030 |
| `harpsichord` | Plucked Keys | Two choirs of plucked wire, an octave apart, with the small noise of the key going back | 6 | 4 | 162,610 | 2589 |
| `marimba` | Marimba | Wooden bars over tubes: warm, dry, quickly gone | 8 | 4 | 78,068 | 2209 |
| `reed` | Reed Piano | Electric piano with struck steel reeds: reedy, warm, growling when hard | 8 | 4 | 80,348 | 2666 |
| `thumb` | Thumb Piano | Plucked metal tongues on a wooden box, with a little buzz | 8 | 4 | 87,182 | 2663 |
| `tine` | Tine Piano | Electric piano with struck tines: bell-like when soft, barking when hard | 8 | 5 | 105,638 | 2765 |
| `vibes` | Vibraphone | Struck metal bars over tubes with turning discs | 8 | 4 | 71,305 | 2677 |

### Grand piano (`piano.c`, whole unit)

A modal model: every partial of every string is a damped sine, two for the lowest 16 of a note, up to 96 a note
and 64 notes at once in the tests, with 72 voices. With pedal and half pedal, dampers, strings that ring with the others, the
soundboard's knock and a room; velocity changes level and spectrum. It is built twice, for DSP 1 and
DSP 2, and leaves no room for effects.

| part | plays | cost at its worst | code | words |
|---|---|---|---|---|
| 0 (DSP 1) | three of five notes, 40 voices, 1098 modes | 230,597 | 3577 | 16032 |
| 1 (DSP 2) | the other notes, 32 voices, 715 modes, and what all strings share | 227,001 | 5612 | 24366 |

Where more modes would sound than fit, the quietest notes lose their highest partials first. Against the
recordings, over 27 notes and three velocities, the level in octave bands differs by 5.8 dB on
average (30 Hz to 16 kHz, three times in the note). It is an approximation of a grand and not a copy: the weak
points are the attack, which has a simple hammer noise and knock, the lowest octave, and partials
whose irregular levels are drawn by chance rather than taken from an instrument. The figures
are of each part built alone; the pair has not run over the link between the DSPs.

### Grand Piano 2 (`piano2.c`, whole unit)

The next version of the grand piano. Both are in the library until somebody has compared them by ear; then one of them goes.
**Unfinished: not measured on the unit yet.**

| part | plays | cost at its worst, reckoned | code | words |
|---|---|---|---|---|
| 0 (DSP 1) | two of three notes, 44 voices, 1064 modes | 231,269 | 3999 | 21821 |
| 1 (DSP 2) | the other notes, 24 voices, 497 modes, and what all strings share | 231,540 | 8076 | 24451 |

`soundc build` finds 75.4 and 76.1 % of a DSP, below these figures, because it does not play the dearest block.

What differs from the first one: notes under the pedal stay (in a fast run over all keys the first one is clearly too soft at
one place in nine, this one at most at one in 500); it sounds wider; the wood fades as slowly as on the recorded grand; the
half pedal works in even steps; it is as loud as the other instruments, 2 to 9 dB softer than the first one; the overtones of
the wound strings lie where they were measured.

A new note takes the voice that holds the least energy, but not that of the lowest held note of a part. Where more modes would
sound than fit, the voices that lose least by it lose their highest ones. Under the pedal, arpeggios and changing chords at 12
to 16 notes a second and a run over all keys lose 6 dB or more in less than 1 % of the semitones that count (within 25 dB of
the whole).

Over 30 notes at three velocities, in octave bands from 30 Hz to 16 kHz and three times in the first two seconds, the level
differs from the recorded grand by 4.4 dB on average from the band of the fundamental up, and by 15.3 dB below it, where most
of the difference is the noise of the recording. The weak points: the treble leans 1 dB to the right where the recording leans
3 dB; the wood of high notes is too soft after 0.4 s; the attack has a simple hammer noise and knock; the lowest octave; keys
and pedal make no noise of their own.

## drums

One engine in C (`lib/kit.h`) plays tables: a drum is a list of modes, bursts of shaped noise and swept sines, and
six square waves make the metal of the machines; no samples. `lib/drums.h` and `lib/hand-drums.h` have the drums, a kit's
own file says which of them it has. One set of controls for all kits: level, tune, decay and pan per drum, and a knob of
its own for kick, snare and hats.

| file | name | sound | voices | presets | cost | code |
|---|---|---|---|---|---|---|
| `bigroom` | Big Room | Loud drums in a hall: long skins and a bloom of air behind them | - | 3 | 109,551 | 4812 |
| `brush` | Brush Kit | Soft skins and brushes for quiet songs and jazz | - | 3 | 93,850 | 4812 |
| `clubanalog` | Club Analog | Punching kick, wide noise snare and bright hats for the dance floor | - | 3 | 83,671 | 4812 |
| `deepanalog` | Deep Analog | Long sine kicks, noise snares and square-wave cymbals of early drum machines | - | 3 | 84,830 | 4812 |
| `digital` | Digital Kit | Frequency-modulated drums and metal: early digital pop and electro | - | 3 | 85,093 | 4812 |
| `industrial` | Industrial | Overdriven kicks, torn snares and struck metal | - | 3 | 85,959 | 4812 |
| `latin` | Latin Percussion | Hand drums, bells and scrapers in place of a drum set | - | 3 | 136,651 | 4812 |
| `lofi` | Lo-Fi | Coarse steps, rolled-off treble and a worn desk: dusty beats | - | 3 | 82,658 | 4812 |
| `seventies` | Dry Seventies | Damped skins, dark hats and a short room: soul and slow funk | - | 3 | 98,875 | 4812 |
| `studio` | Studio Kit | Natural drums in a treated room: a kit for most songs | - | 3 | 102,681 | 4812 |

## midi

| file | name | sound | cost | code |
|---|---|---|---|---|
| `guitar-to-midi` | Guitar to MIDI | Plays any instrument from a guitar or bass, one note at a time. Unfinished: about 14 extra notes for 100 played in scales on an electric guitar; in music with chords about every third note starts wrong | 40,138 | 4936 |

Method: normalised difference function with a window that grows with the period (A. de Cheveigné, H. Kawahara,
JASA 2002; P. McLeod, G. Wyvill, ICMC 2005). Results on synthesised strings:
`midi/test/report.py`; on recordings of an acoustic (GuitarSet) and an electric guitar (Guitar-TECHS): `midi/test/proof.py`.
**Not ready to play a synthesiser cleanly.** On recordings of a guitarist and a guitar that it was not made with, scales
on an electric guitar gave 14 false notes for 100 played, 28 on low E, with 3 missed and 1 wrong; an acoustic guitar gave
6 false, 6 missed and 4 wrong. The goals are 3, 5 and 2. What does hold: a note after a gap comes within 11 ms on the high
strings and 22 ms on low E (95 of 100 notes, electric scales). A note while the string still rings comes up to 32 ms later with
`Joined` at Checked, about a thirtieth of a second, and few false notes sound; At Once does not wait, and many notes sound that nobody played. Bass notes take up to 50 ms, and were tried on synthesised
strings only. The recordings do not tell which pickup was used.
Chords are not followed: a prototype was not worth its errors.
`Slur` ties slides and about four of ten hammer-ons; the goal is nine of ten and is open.
