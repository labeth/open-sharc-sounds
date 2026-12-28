# Parts of the guitar sounds that only the record holds

Each part of the drives, amplifiers, cabinets, dynamics and equalisers was taken out once, and each control
was reversed and made dead, to see whether a test notices (the sounds of 23 December 2026, 397 changes). Six of them
did not build and were tried again by hand. Of the other 391, 348 were noticed by a rule. In 43 a part was
missing and at most `character.py` noticed, which compares a sound with its record. A record is renewed when a
sound is meant to change, so it does not say which change does harm.

Of these 43, 31 have a rule in `identity.py` since then, and one part, which changed nothing by more than
0.1 dB, is gone (the first coupling of `basslarge`). The rest is below, with two parts found by other ways.
**When a record of one of these sounds is renewed, look at the part named here.**

| sound | part | what its loss changes, and why there is no rule |
|---|---|---|
| `hollow` | `softlimX(2)` before the rectifier | bands by less than 1 dB; harmonics by 0.5 dB, in Hollow Wall one of them by 11 dB: no rule was found that says which is right |
| `hollow` | `gainX(0.4 + oct * 1.2)` | the octave's level by 2.4 dB: a balance that the Octave knob sets anyway |
| `hollow` | `lpX(6500)` | acts where the sound is some 50 dB down or more |
| `hollow` | `lp1(4200)` of Full (by hand) | acts where the sound is some 50 dB down or more |
| `ironpre` | `trafo(12, iron)` | a harmonic by 1.5 dB, in one preset |
| `sweepmetal` | `softlimX(0.8)` | aliasing only, still under -64 dB |
| `basslarge` | `triodeX(1, 0.5)` | harmonics by 3 to 6 dB: can be heard, and no rule was found that holds for its presets |
| `basslarge` | `trafo(14, 0.15)` | bands by 1.2 dB |
| `bassmodern` | `hp1(18)` | 1.8 dB at 25 Hz, under the lowest string |
| `bassmodern` | `softlimX(1.6)` | the top by 1.3 dB; the third harmonic, at -44 dB, by 5 dB |
| `squash` | `hp1(90)` in the detector | harmonics at -57 dB by 3 dB |
| `squash` | `softlimX(1.2)` | the very top by 1.3 dB |
| `gated` | its antialiasing (third review) | aliasing only |

Two more fail a rule in one preset only, by a small margin, so a change of the rule may lose them:
`triodeX(1, 0.4)` of `chimesmall` and `inputX(12, 15, 0.8, 0.4)` of `rawsmall`.
