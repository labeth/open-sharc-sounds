# Catalogue: drives, amplifiers, cabinets, dynamics, equalisers

Our own models with our own names. Each circuit family is written from published equations and general
circuit knowledge; no code, measurement, impulse response or parameter of a product is used, and no unit
was measured. Component values are typical ones for the circuit, and the voicing of the cabinets is an
estimate from the physics in `lib/guitar.lib`: **nobody has compared these sounds with the hardware they
recall, and nobody has listened to them yet**.

Cost: percent of one DSP at 48 kHz on the simulated ADSP-21469, for the module as `soundc` builds it, in
the worst block while the controls move (`test/check.py --sharc`),
measured on 2026-12-23, before all sounds were brought to one loudness. Code is in instructions; the target is 3000, and 5000 for an amplifier. Many drives
and amplifiers run at four times the sample rate: that keeps folded overtones out of high
notes (REQ-SND-891) and is what they cost more. Over the target for code: none.
Alias: dB off the harmonics of a 1.25 / 4.2 kHz tone under 20 kHz, default setting.
`capture` and `ircab` were measured without an item loaded, so without model or convolution; the unit adds what the item costs.

## Loudness

Chords on a guitar, or a line of single notes on a bass, through an amplifier into a cabinet play at -23 LUFS
(ITU-R BS.1770), like the instruments and with the other effects behind them: every amplifier and cabinet within
1.5 dB in the usual chain at its default, within 2 dB in its presets (`test/chain.py`). `capture` is as loud as the
model it plays. Drives, dynamics and equalisers stay within 4 dB of what goes in; most drives are 2 dB over it.
These presets are louder on purpose, against the default of their sound:

| sound | preset | louder by |
|---|---|---|
| `blend` | Clean Boost | 6.5 dB |
| `cleanboost` | Bright Push | 4 dB |
| `cleanboost` | Fat Push | 4 dB |
| `guitar7` | Solo Boost | 8.5 dB |
| `limiter` | Flat Out | 12 dB |
| `limiter` | Louder | 8.5 dB |
| `middle` | Amp Tightener | 9 dB |
| `parametric` | Lead Lift | 5 dB |
| `treblebooster` | Amp Pusher | 11 dB |
| `vintage` | Amp Kicker | 8 dB |

## drive (target under 12 %)

### Soft clipping in an op-amp feedback loop

Clean signal plus a limited difference; the gain leg sets the bass corner. Circuit equations: Yeh, Abel, Smith, "Simplified, physically-informed models of distortion and overdrive guitar effects pedals", DAFx-07.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `middle` | Middle Drive | Midrange overdrive: soft clipping in the feedback path of an op-amp, with the clean signal always present | 2.5 | 861 | -108/-60 |
| `clear` | Clear Drive | Uncoloured overdrive with bass cut before and treble cut after the clipping, and three clipping modes | 2.7 | 955 | -132/-92 |
| `dual` | Dual Drive | Two complete overdrives in series, each with its own gain and tone, for stacked sounds | 7.4 | 1881 | -112/-93 |
| `inverter` | Inverter Drive | Overdrive from logic inverters used as amplifiers: soft symmetric rails, fuzzy bloom at high gain | 4.3 | 1277 | -98/-68 |

### Op-amp gain with diodes to ground

Gain-bandwidth limit of the op-amp before a hard shunt clipper; DAFx-07 as above.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `vintage` | Vintage Distortion | Early op-amp distortion whose bass thins out as the gain rises; germanium or silicon clipping | 5.8 | 1544 | -84/-71 |
| `slew` | Slew Distortion | Hard-clipping distortion whose slow op-amp turns the treble into a growl as the gain rises | 6.3 | 1705 | -84/-57 |
| `notch` | Notch Distortion | Transistor booster into an op-amp clipper and a scooped tilt tone control: bright, cutting, classic | 4.3 | 1215 | -87/-71 |

### Blended clean and clipped paths

Crossfaded or band-split paths; first-order splits add up to the input.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `blend` | Blend Drive | Transparent overdrive: a clean path is faded against a germanium-clipped one by one drive control | 4.5 | 1485 | -120/-95 |
| `bassdrive` | Bass Overdrive | Two-band bass overdrive: the lows stay clean and compressed under a driven upper band | 3.6 | 1102 | -118/-75 |
| `bassfuzz` | Bass Fuzz | Square, thick bass fuzz with a clean blend that keeps the fundamental | 5.4 | 1554 | -96/-69 |
| `bassdi` | Bass Preamp DI | Bass preamplifier with valve-style drive, amp voicing and a direct blend: a finished recorded sound | 7.8 | 2220 | -138/-84 |

### Transistor fuzz

Common-emitter stages as asymmetric limiters whose ratio follows the bias; full-wave rectifier for the octave.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `roundfuzz` | Round Fuzz | Two-transistor fuzz: thick and woolly, cleans up with the guitar volume; germanium or silicon | 11.0 | 2608 | -90/-74 |
| `attack` | Attack Fuzz | Three-transistor fuzz: more attack and cut than the round one, with long sustain | 11.4 | 2610 | -71/-60 |
| `gated` | Gated Fuzz | Voltage-starved fuzz: splats, zips and stops dead between notes | 10.1 | 2353 | -81/-68 |
| `sustain` | Sustain Fuzz | Four-stage fuzz with long sustain, a scooped tone control and five sets of component values | 7.3 | 1858 | -87/-70 |
| `hollow` | Hollow Fuzz | Wild fuzz with octave from a transistor phase splitter and a switchable one-kilohertz hollow | 8.6 | 2086 | -106/-81 |
| `octave` | Octave Fuzz | Fuzz into a transformer and full-wave rectifier: a ringing octave above, strongest high on the neck | 9.1 | 2211 | -112/-64 |
| `treblebooster` | Treble Booster | Single germanium transistor with a tiny input capacitor: pushes an amp into singing treble and upper middle | 2.6 | 929 | -91/-56 |

### Stacked clipping with fixed equalisation

Two limiters between resonant filters.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `buzz` | Buzz Distortion | Heavy clipping between two resonant peaks, at 90 Hz and 1 kHz: a wall of buzz | 8.0 | 2229 | -80/-62 |
| `sweepmetal` | Parametric Metal | Two clipping stages between a mid peak and a deep EQ with a sweepable middle: saturated modern metal | 7.7 | 2225 | -75/-72 |
| `tight` | Tight Distortion | Modern high-gain distortion with separate tightness, a fast gate and a precise low end for low tunings | 8.2 | 2163 | -79/-68 |
| `stackbox` | Stack Distortion | Op-amp distortion through a full treble-middle-bass network: an amplifier stack in a box | 8.6 | 2072 | -85/-84 |

### Boosts and preamplifiers

Rails, triode stages (Pakarinen, Yeh, CMJ 33(2), 2009), transformer flux.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `cleanboost` | Clean Boost | Linear boost with bass and treble shelves; it only bends when it reaches the supply rails | 2.7 | 1176 | -141/-108 |
| `valvedrive` | Triode Drive | Overdrive from two real triode stages with their blocking and bias shift, and a two-band EQ | 5.0 | 1441 | -104/-77 |
| `ironpre` | Iron Preamp | Studio preamplifier with input and output transformers: subtle weight and glue, or audible iron when driven | 2.7 | 1118 | -128/-122 |

## amp (target under 22 %)

### Clean, tone network early

Network between the first two stages, from the circuit equations; Yeh, Smith, tone stack discretization, DAFx-06.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `cleanlarge` | Large Clean Combo | Large clean combo: deep, scooped, glassy, with a stiff power section | 7.3 | 1946 | -132/-116 |
| `focused` | Focused Lead | Tone network before the gain, five-band graphic equaliser after it: tight, singing, focused | 20.7 | 4733 | -80/-58 |
| `smoothlead` | Smooth Overdrive | Tone network first, two overdrive stages after it: smooth, touch sensitive | 20.5 | 4416 | -98/-46 |

### Early circuits

Network after a cathode follower or a single tone control, valve rectifier sag.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `rawlarge` | Raw Large Combo | Early large combo circuit: fat low middle, raw drive, supply squeeze | 19.2 | 4171 | -96/-86 |
| `rawsmall` | Raw Small Combo | Small single-ended combo with one tone control: compressed, harmonically rich | 7.5 | 1974 | -87/-61 |

### Crunch, network after the gain

Cascaded triodes, cathode follower, network, presence in the feedback loop of the power stage.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `opencrunch` | Open Crunch | Head driven by its power stage: open crunch, strong upper middle, big transformer | 19.8 | 4269 | -61/-39 |
| `barking` | Barking Lead | Master-volume head: a cold-biased extra stage gives tight, barking hard rock | 21.0 | 4504 | -46/-38 |
| `vocal` | Vocal Lead | Four round gain stages behind a middle lift, and a power stage that blooms: a singing, liquid lead | 21.3 | 4644 | -95/-89 |
| `loudclean` | Loud Clean | Large head with a very stiff power section: stays clean when loud, punchy, strong upper middle | 7.4 | 1925 | -111/-108 |
| `thick` | Thick Head | Head with fuzzy, thick low middle and a stepped low-cut voice | 14.4 | 3185 | -66/-34 |
| `touch` | Touch Head | Head without much feedback: explosive, harmonically rich, cleans up from the guitar | 21.4 | 4599 | -94/-82 |

### Cathode-biased, no feedback

Early power stage saturation, strong loudspeaker impedance peak.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `chime` | Chime Combo | Class A combo without power amplifier feedback: bright, chiming, compressed | 17.3 | 3855 | -71/-42 |
| `chimesmall` | Small Chime Combo | Smaller class A combo: earlier break-up, more middle, looser bass | 7.3 | 1863 | -90/-65 |

### Modern high gain

Several stages in series, cold-biased clipper, depth and presence.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `loose` | Loose High Gain | High-gain head: uncut lows into a cold clipper and a sagging supply: huge, scooped, slow | 19.8 | 4356 | -47/-46 |
| `precise` | Precise High Gain | High-gain head: controlled lows, fine-grained saturation, active equaliser | 17.8 | 4272 | -47/-39 |
| `percussive` | Percussive High Gain | Ultra-tight modern head for eight strings: fast, dry attack, built-in gate and grind control | 16.4 | 3743 | -61/-71 |
| `transistormetal` | Transistor Metal | Solid-state high gain: razor-sharp, dry, scooped | 10.8 | 2723 | -56/-57 |

### Small and odd

Small transformer; piezo preamplifier with body modes; solid-state rails.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `cheap` | Cheap Combo | Cheap combo with a tiny transformer: early mush, wonderful for slide | 16.3 | 3484 | -88/-75 |
| `acoustic` | Acoustic Preamp | Preamplifier for piezo pickups: tames the quack, adds a wooden body, notch against feedback | 2.2 | 1181 | -114/-102 |
| `transistor` | Transistor Clean | Solid-state clean combo: flat, bright, immediate, with hard rails and a diode distortion | 10.0 | 2722 | -133/-130 |

### Bass

Big or small valve output stage; solid-state with a field-effect output curve.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `basslarge` | Large Bass Valve | Large valve bass head: warm growl, much headroom, switchable middle | 15.8 | 4207 | -110/-109 |
| `basssmall` | Small Bass Combo | Small valve bass combo: round, thumpy, gently compressed | 7.5 | 1855 | -97/-86 |
| `bassmodern` | Modern Bass Head | Clean solid-state bass head with valve colour, compressor and four-band equaliser | 6.6 | 1961 | -100/-91 |
| `bassgrowl` | Bass Growl Head | Solid-state bass head whose field-effect output stage bites: middle growl with a tight bottom | 9.6 | 2725 | -101/-86 |

### Neural capture

Runs a model of the user in the engine.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `capture` | Neural Amp | Plays your own neural capture of an amplifier or pedal, with input level and tone controls | 1.4 | 838 | -133/-130 |

## cab (target under 6 %)

### Open guitar boxes

Box resonance, rear wave with its path difference, cone modes (Fletcher, Rossing, "The physics of musical instruments", ch. 10).

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `g110small` | Practice 1x10 | Small open combo with one ten: midrange bark, little bass | 5.2 | 2085 | -117/-134 |
| `g112open` | Open 1x12 Clean | Open-back single twelve with a smooth ceramic speaker | 5.5 | 2166 | -125/-133 |
| `g112alnico` | Alnico 1x12 | Open single twelve with an alnico cone: chiming upper middle, soft bass | 5.6 | 2191 | -121/-134 |
| `g112nasal` | Nasal 1x12 | Small open box with a light cone that breaks up early: nasal | 5.5 | 2172 | -122/-133 |
| `g115field` | Open 1x15 | Single fifteen in an open box: broad, dark, airy | 5.6 | 2193 | -121/-130 |
| `g18pocket` | Pocket 1x8 | Tiny practice amplifier: boxy, honking, charming through a loud mix | 5.1 | 2066 | -124/-127 |
| `g212alnico` | Alnico 2x12 | Open-back pair of alnico twelves: bell-like | 5.9 | 2323 | -127/-133 |
| `g212stiff` | Stiff 2x12 | Stiff, bright pair for clean sounds | 5.6 | 2249 | -124/-135 |
| `g410open` | Open 4x10 | Four alnico tens in an open box: punch and shimmer with a big throat | 5.9 | 2326 | -125/-134 |

### Closed guitar boxes

Closed-box high-pass, cone modes, beaming, neighbouring cones as delayed paths.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `g212closed` | Closed 2x12 Modern | Oversized closed pair with modern ceramic speakers: tight and deep | 5.7 | 2285 | -119/-134 |
| `g412woody` | Woody 4x12 | Closed four twelve with light cones: woody, creamy middle | 5.8 | 2340 | -123/-126 |
| `g412forward` | Forward 4x12 | Closed four twelve with loud ceramic speakers: a strong peak at 2.5 kHz | 5.8 | 2340 | -114/-132 |
| `g412clear` | Clear 4x12 | Closed four twelve with stiff cones: clear, tight, slightly hollow | 5.7 | 2313 | -113/-131 |
| `g412over` | Oversize 4x12 | Oversized closed four twelve: enormous low end under aggressive middle | 5.9 | 2343 | -123/-129 |
| `g412lead` | Dark Lead 4x12 | Closed four twelve with heavy-cone speakers: smooth, thick, singing | 5.7 | 2323 | -124/-133 |

### Bass boxes

Ported or closed tuning, horn on the four ten.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `b115` | Ported Bass 1x15 | Ported single fifteen: a round thump | 5.0 | 2058 | -121/-128 |
| `b118` | Bass 1x18 Deep | Folded eighteen: slow, vast, for dub and drones | 4.6 | 1932 | -121/-114 |
| `b212` | Bass 2x12 Light | Light ported two twelve: warm and quick | 5.5 | 2222 | -125/-132 |
| `b410` | Bass 4x10 Horn | Tight ported four ten with a level control for its horn | 5.3 | 2163 | -124/-130 |
| `b810` | Sealed Bass 8x10 | Sealed eight ten: the hard, tight punch of loud rock bass | 5.8 | 2315 | -122/-130 |

### Other

Small plastic case; flat monitor; convolution with a response of the user.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `radio` | Transistor Radio | Three-inch speaker in a plastic case: telephone range, rattly | 4.6 | 1929 | -119/-133 |
| `fullrange` | Full-Range Monitor | Two-way monitor: nearly flat, for direct sounds, acoustic guitar and synthesizers | 4.3 | 1850 | -134/-137 |
| `ircab` | Your Cabinet | Plays your own impulse response, up to 40 ms, without latency; a general speaker voice until one is chosen | 1.6 | 1570 | -75/-78 |

## dynamics (target under 4 %)

### Compressors

Log-domain gain computer: Giannoulis, Massberg, Reiss, JAES 60(6), 2012; gain cells after the laws of the light-dependent resistor, field-effect, transconductance and remote cut-off types.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `softknee` | Studio Compressor | Clean compressor with a soft knee, automatic make-up gain, side-chain filter and parallel mix | 2.8 | 661 | -102/-107 |
| `opto` | Optical Compressor | Light-dependent resistor leveller: slow, program dependent, almost invisible | 3.4 | 1079 | -85/-88 |
| `fet` | FET Compressor | Field-effect limiting amplifier: microsecond attack, aggressive, exciting | 3.8 | 1091 | -80/-75 |
| `squash` | Squash Box | Two-knob pedal compressor around a transconductance amplifier: country snap and endless sustain | 3.0 | 975 | -102/-96 |
| `valvecomp` | Valve Compressor | Remote cut-off valves: the ratio grows with the level, soft and thick, for glue | 3.3 | 1102 | -104/-97 |
| `bass2band` | Two-Band Bass Compressor | Separate compression of lows and highs, so a low string no longer ducks the slap | 3.3 | 664 | -103/-110 |

### Limiting, gating and shaping

Sliding maximum and average for the ceiling; hysteresis and hold; two envelope followers against each other.

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `limiter` | Look-Ahead Limiter | Stereo ceiling that no peak passes: 1.3 ms of look-ahead, inaudible until pushed | 3.7 | 589 | -154/-154 |
| `gate` | Noise Gate | Gate with hysteresis, hold and adjustable floor, keyed by a filtered copy of the signal | 1.9 | 569 | -153/-152 |
| `noisefade` | Noise Fade | Noise reducer without a hard edge: a treble filter that follows the note and a gentle expander | 2.2 | 473 | -154/-153 |
| `deharsh` | De-Harsh | Ducks one adjustable band only while it is too loud: pick scrape, fizz, sibilance | 1.6 | 640 | -108/-89 |
| `transient` | Transient Shaper | Raises or softens the attack and the sustain of every note, independent of the level | 3.8 | 495 | -98/-98 |
| `swell` | Auto Swell | Fades every new note in like a volume pedal: violins and pads from a guitar | 0.7 | 460 | -152/-152 |

## eq (target under 4 %)

### Equalisers

State variable filters after Simper, "Linear trapezoidal state variable filter", 2013; shelves and bells after Bristow-Johnson, "Audio EQ cookbook".

| file | name | sound | cost | code | alias |
|---|---|---|---|---|---|
| `parametric` | Parametric EQ | Stereo equaliser: two shelves, two sweepable bells and both cuts. Bands on the same frequency add up: turn Level down then | 2.9 | 1299 | -148/-147 |
| `graphic10` | Ten-Band Graphic | Stereo graphic equaliser with octave bands | 3.3 | 1483 | -154/-154 |
| `guitar7` | Guitar Graphic | Seven bands where the guitar lives | 1.4 | 779 | -154/-154 |
| `tilt` | Tilt | One knob from dark to bright around a movable pivot, stereo | 0.5 | 575 | -151/-151 |
| `cuts` | Low and High Cut | Stereo high-pass and low-pass with selectable slope and resonance | 1.5 | 736 | -141/-141 |
| `passive` | Passive EQ | Valve-buffered passive equaliser that boosts and cuts the lows at once: weight without mud, air without bite | 3.1 | 1148 | -140/-122 |
| `console` | Console EQ | Three-band desk equaliser with inductor-style middle and a driven input stage | 3.1 | 1350 | -141/-114 |
| `dynamic` | Dynamic EQ | Two bells that move only when their band gets loud (or soft): keeps the low end and the bite in check | 2.6 | 616 | -132/-130 |

## To judge by ear

These sounds do what their description says by a small margin only. Whether it is enough to be heard is for a listener,
with the sound as it was before 25 December 2026 beside it. Nobody has listened yet.

| sound | listen for | measured before, now | limit |
|---|---|---|---|
| `vocal` | Does the note bloom after the pick? | 0.0 dB, 1.5 dB | over 1 |
| `touch` | The same, with a hard stroke | 0.7 dB, 1.2 dB | over 1 |
| `basslarge` | Does it stay clean at a hard touch, Gain 2, Master 5? | -26 dB, -42 dB | under -40 |
| `cheap` | Does it break up early, at Volume 3 and a soft touch? | -31 dB, -29 dB | over -30 |
| `radio` | Does a loud note rattle, and is it a rattle or only dirt? | -49 dB, -34 dB | over -36 |

## Rigs

Whole presets for a guitar or a bass, in `rigs/`, with snapshots on the footswitches 1 to 5, switches of their own on 7 to 11
and a pedal, each explained by a sentence (`python3 library/test/rigs.py --export DIR` writes them for the unit).
`test/rig_promises.py` holds a check for every sentence of a rig that says how it sounds, and what each check rests on.
The last column is what only a listener can say; **nobody has listened yet**. A rig with two amplifiers side by side waits: the unit plays the guitar through one row of sounds.

| file | name | what it is | louder than the rest, dB | load DSP 1 / DSP 2 in % | for a listener |
|---|---|---|---|---|---|
| `acoustic` | Acoustic on Stage | Makes the pickup of an acoustic guitar sound like the guitar. | Solo 3 | not measured yet | Does it sound like wood, or still like a pickup? |
| `arpeggio` | Chiming Arpeggios | Ringing chords whose notes dance on in the echo. | Lead 3 | not measured yet | Does the echo dance with the hand, or trip over it? |
| `ballad` | Chorused Ballad | A wide, clean sound for slow songs. | Solo 3 | not measured yet | Is it wide without swimming? |
| `bassfuzz` | Fuzz Bass | A fuzz with the clean bass still under it. | Wall 2 | not measured yet | One bass, or a bass and a fuzz beside it? |
| `bassrock` | Driven Bass | A pick, a large stack and a rough edge that keeps the low end. | Solo 2 | not measured yet | Does the pick come through a loud band? |
| `bassround` | Round Bass | Clean, warm and even. | - | not measured yet | Is it warm without mud? |
| `bassslap` | Slap Bass | Bright, tight and quick. | Solo 2 | not measured yet | Does the thumb hit without booming? |
| `classicrock` | Classic Rock | Crunchy chords from a loud stack. | Lead 3 | not measured yet | Can every string of an open chord be heard? |
| `country` | Country Snap | Bright and quick, with a short echo behind every note. | Solo 3 | not measured yet | Does it snap, or does the compressor squash it flat? |
| `deathsaw` | Death Metal Saw | A tone like a chain saw, all knobs up. | Solo 3 | not measured yet | A saw, or only hiss? |
| `doom` | Slow Doom | Very slow, very low, very heavy. | - | not measured yet | Heavy, or only slow and dull? |
| `funk` | Funk Rhythm | Tight, clean sixteenth notes that sit on top of the drums. | Solo 2 | not measured yet | Does it sit in front without hurting? |
| `fuzzwall` | Wall of Fuzz | Huge chords that fill the whole room. | Solo 3 | not measured yet | Is the chord still a chord? |
| `garage` | Garage Noise | A dying fuzz box into a small amplifier. | Solo 2 | not measured yet | Broken in a good way? |
| `harmony` | Two Guitars | Your solo with a second guitar that plays along in the key of A minor. | Harmony 3, Alone 3 | not measured yet | Does the second guitar slip or gargle when the notes change? |
| `jazz` | Jazz Box | Warm and dark, for chords and single notes on the neck pickup. | Melody 2 | not measured yet | Warm without being dull? |
| `loudblues` | Loud Blues | A large amplifier near its limit, for heavy strings and strong hands. | Lead 3 | not measured yet | Does it answer the touch? |
| `modern` | Modern Low Tuning | Percussive riffs for seven strings or a low tuning. | Lead 3 | not measured yet | Do fast low notes stay apart? |
| `octavefuzz` | Octave Fuzz | A solo with a ghost an octave higher; best on the neck pickup above the twelfth fret. | Octave 3, Fuzz 3 | not measured yet | Does the ghost sing, or only buzz? |
| `organ` | Guitar Organ | Chords that sound like an organ through a turning speaker. | - | not measured yet | Would you take it for an organ? |
| `postrock` | Post-Rock Crescendo | From a whisper to a storm in four steps. | Storm 3, Lead 4 | not measured yet | Do the four steps feel like one rise? |
| `punk` | Punk | Fast, loud and dry. | Solo 3 | not measured yet | Is it fun? |
| `reggae` | Reggae Off-beats | Short, dry chords between the beats, and an echo to throw. | - | not measured yet | Is the chord short enough, and the echo dark enough? |
| `rockabilly` | Rockabilly | One quick echo makes every note bounce. | Solo 3 | not measured yet | Does the echo bounce with a fast shuffle? |
| `seventies` | Seventies Riff | Heavy riffs with air around them. | Solo 3 | not measured yet | Is there air around the riff? |
| `sixtiesfuzz` | Sixties Fuzz | Woolly fuzz that swirls, with a wah in front. | Fuzz 2, Swirl 2, Wah 2 | not measured yet | Does it clean up with the guitar volume? |
| `slide` | Slide Lead | Long, even notes for a glass or steel slide. | Lead 3 | not measured yet | Does the slide sound sweet, not nasal? |
| `slowblues` | Slow Blues | A warm lead that answers your touch. | Lead 3, Climax 4 | not measured yet | Would you hold a note just to hear it? |
| `smallcombo` | Small Combo | A little amplifier that breaks up when you dig in. | Lead 3 | not measured yet | Is the step from clean to rough smooth? |
| `smoothsolo` | Singing Lead | Smooth, endless notes for long solos. | Lead 3 | not measured yet | Does it sing, or whistle? |
| `surf` | Surf | Wet spring reverb and a tremolo like waves. | - | not measured yet | Do the springs drip? |
| `swells` | Ambient Swells | Chords without a beginning that hang in the air. | - | not measured yet | Does the cloud stay in tune with the chord? |
| `synthbass` | Synth Bass | A synthesiser that follows your bass, one note at a time. | - | not measured yet | Does it follow quick notes without stumbling? |
| `tapping` | Tapping | Very clean and even, so that both hands are equally loud. | - | not measured yet | Do both hands sound like one instrument? |
| `thrash` | Thrash Rhythm | Palm-muted riffs that stop when your hand does. | Lead 3 | not measured yet | Tight without being thin? |
| `wahlead` | Wah Lead | A solo that talks under your foot. | Wah 3, Lead 3 | not measured yet | Does the wah talk over its whole way? |

## The unit beside the PC

The unit and the PC do not compute alike to the last bit, so a sound that plays in the simulated DSP is compared with
the same C on the PC. The difference has to stay 80 dB under the sound.

Mended on 25 December 2026: four sounds hung on the last bit of the coefficients of a filter at low frequencies.
`svfs` in `lib/base.lib` has the form of `lib/filter.h` now, and `acoustic` plays its body with `bpq` instead of `mode`:

| sound | difference before | now |
|---|---|---|
| `percussive` | -75 dB | -116 dB |
| `cuts` | -78 dB | -123 dB |
| `console` | -78 dB | -118 dB |
| `acoustic` | -64 dB | -124 dB |

Mended on 24 December 2026: `ircab` without a response differed by -46 dB, because the filters of `lib/filter.h` hung on
the last bit of their coefficients at low frequencies. They have another form now, and the difference is -95 dB
(`capture` -98 dB, `spring` -110 dB). It costs `ircab` 0.5 % of one DSP, `capture` 0.2 % and `spring` 0.7 %.
