# Practice mode of Sound Studio: plan

A player learns songs with the studio: it shows what to play, listens, marks it, and names the one thing to
work on next. State on 2026-12-25: a guitar on any audio interface is heard and marked, with strumming patterns; the
keys of a MIDI keyboard are marked; what to do today follows from what was played; songs come from a file of the
studio's own form. Without an instrument an example is shown, and the page says that nobody plays. Everything was
tested with recordings and made-up keys, nothing yet with an instrument in somebody's hands (section 4c). Code in `open-sound-studio`: `src/pages/practice`, `src/lib/practice`; measurements:
`listen-proof`.

## 1. What the player does

| Step | Guitar | Keyboard |
|---|---|---|
| Choose | A song or exercise with origin, level and length; beside it a short plan for today | The same list for keys |
| Get ready | Tune string by string; part, tempo, how much of it, which bars, left or right hand | The keys are found by MIDI; the same choices |
| Play | One bar is counted in. Chord shape now and next, tablature moving to a line, a sign for every note | Falling notes with finger numbers on a drawn keyboard |
| Result | Points, marks by bar, early and late on one axis | The same |
| Work on it | One advice with a loop and a tempo; the tempo rises after two good rounds | The same |
| Again | The whole song, or tomorrow: the plan brings it back | The same |

**The player never listens through the computer.** The guitar is heard from the unit or amplifier, the keyboard from the
unit or its own speakers. The page does not play the live input back and says so. The computer's delay therefore only
shows in the picture: a mark appears 0.3 to 0.6 s after the note, which is planned for.

**Time.** Marks use the place of the strike in the recorded stream, never the moment at which the answer is ready.
One number has to be known: how far the backing, as it is heard, is from the input in that stream.
- With the unit, the backing goes over USB and is mixed in the unit, so the offset is constant. The page measures it by
  itself: it sends a short, quiet test signal on a spare USB output that the unit loops to a spare input, and finds it in
  the stream. It repeats this when the stream restarts. The player does nothing.
- With another interface or a microphone, the player plays along with eight clicks once; the median is the offset.
- The audio thread gives the listener blocks of 50 ms of the raw input and the place of the backing, both counted in frames
  of the same clock. Built, as are the eight clicks; the measurement by the unit is not.
- The picture follows the backing as heard: position = frames played by the audio clock minus the output's delay
  (`outputLatency`, corrected by the same measurement), read anew for every picture.

## 2. Song format

One JSON file for each song (`src/lib/practice/song.ts` in `open-sound-studio`): title, origin, arrangement, licence, key, tempo, beats,
sections, chord names, fingers for each shape, parts. A guitar event is `[beat, length, "x32010"]`, a keyboard event
`[beat, length, "R3", "E4"]` (hand and finger, notes). To be added with the backing: a tempo map, drum, bass and key parts
that name sounds of the library, and the preset for the guitar.

| Import | How | Licence, size |
|---|---|---|
| MIDI | Own reader, about 300 lines | ours |
| MusicXML and the common tablature files | `@coderline/alphatab` 1.9.0 (npm), as a reader only, loaded when a file is opened | MPL-2.0, may be combined with GPL-3.0; 1.2 MB, 311 kB compressed |

Imported files stay in the browser's storage; the page offers no way to share or upload them. Without chord names the
studio works them out from the notes (built and tested). Without fingering it proposes strings and frets: the cheapest
path through all possible positions, where a cost stands for stretch, moving the hand, high frets and lost open strings;
for the keyboard the same with finger spans. The proposal is marked as one and can be changed.

## 3. Showing

Built as sketches: tablature moving to a fixed line with fret numbers; for chords the shape to grip and the next one with
the beats until then; falling notes with finger numbers; a map of the bars with a sign for each. A staff comes later, from
the same data. Chord names are 100 px high and fret numbers 24 to 32 px at 1440 x 900, to be read from 2 m. Every state
has a sign and a word beside its colour; the left hand is striped, not only darker. Light and dark; left-handed shapes are
mirrored; on a phone the same page in one column. With reduced motion the notes move once a beat.

## 4. Marking

| | Guitar | MIDI keyboard |
|---|---|---|
| Pitch | Each expected note: right, wrong, or not sure | exact |
| Chord | All its notes; the silent string is named | exact |
| Time | From the strike; of a strum its middle, between the first and the last string | exact |
| Length | Not in the first version (a ringing string is no mistake) | exact, shown but not counted |
| Extra notes | Only a wrong strike near a beat | counted and shown |
| Loudness, pedal | no | shown as evenness; not counted |

On time means within 100 ms (relaxed), 60 ms (normal) or 35 ms (strict). **Points:** one for each note or chord, half of
one if it is right but early or late, none if wrong or missed, divided by all that could be judged. What the studio is
*not sure* about gets a question mark, costs nothing and is left out of the division; the page says how many marks were sure. If fewer than a
third are sure, the page says that the signal is poor and gives no points. (First this said: if more than a third is unsure. That would
take the points from 57 of the 108 performances of players 04 and 05 that were played as written, because the notes of a strummed chord are often in doubt. With
the present limit it is 38, of which about 24 had hardly a sure mark at all. ADR-SND-POINTS-LIMIT has the other figures.) If fewer than half are sure, the page
says that the points rest on less than half of the marks.

### What the proof measured

The checker looks at the spectrum of the 250 ms after a strike and of the moment before it. For each expected note it
weighs how far its partials stand out against those a fret beside it, how strong they are and how much they rose; the odd
partials must say the same, and partials halfway between speak against it. A partial that another note of the chord shares
counts little. This is a rule with a few numbers, no network. It was set on two acoustic players and one
electric one, then measured on **three other players** (GuitarSet 02 and 03, Guitar-TECHS P2; both CC BY 4.0).
Goals: right marked wrong below 1 %, wrong marked right below 5 %. The first measurement called up to 2.9 % of right
notes wrong, so the lower limits were set again, on the learning players only. This table is thus a second use of the
held-back players, a little kinder than fresh ones would be.

| Rightly played (held-back players) | Cases | Right | Wrong | Not sure |
|---|---|---|---|---|
| Single notes, electric scales | 2980 | 98.7 % | 0.0 % | 1.3 % |
| Single notes, acoustic solos | 3840 | 98.1 % | 0.1 % | 1.9 % |
| Single notes among chords, acoustic | 883 | 84.8 % | 0.3 % | 14.8 % |
| Single notes among chords, electric | 1200 | 79.6 % | 0.6 % | 19.8 % |
| Chords strummed, acoustic | 2597 | 67.9 % | 0.1 % | 32.0 % |
| Chords, electric | 566 | 70.1 % | 0.0 % | 29.9 % |
| Open, barre and power chords, synthetic strings | 360 | 94 to 99 % | 0.0 % | 1 to 6 % |

| Mistake | Marked right: acoustic / electric | Marked wrong: acoustic / electric |
|---|---|---|
| Single note a semitone off (solos / scales) | 0.7 / 0.0 % | 74 / 94 % |
| Single note an octave off (solos / scales) | **8.6** / 0.0 % | 43 / 60 % |
| The open string beside it (solos / scales) | 0.2 / 0.0 % | 78 / 90 % |
| Chord: one finger a fret off | 1.6 / 0.0 % | 22 / 20 % |
| Chord: major for minor | 2.0 / 0.5 % | 30 / 18 % |
| Chord: the next chord of the song instead | 1.6 / 0.0 % | 21 / 21 % |
| Chord: **one string silent** | 4.3 / 0.9 % | 20 / 12 % |
| The same, synthetic barre / open / power | **37 / 33 / 23 %** | 25 / 34 / 43 % |

So the checker is seldom unfair, but in real strumming it is often not sure, also about mistakes. A silent string whose
note also sounds an octave away in the chord, as in most open and barre chords, passes in up to a third of the cases.
When only some strings are in doubt, the page says so: "G, not sure about the B string". The coach waits for three cases.

**A network instead?** An own network (8001 weights, same recordings) was compared at limits chosen the same way, before
the lower limits were moved. It calls 86.4 % of the strummed acoustic chords right (rule 67.9 %), but passes a silent string
in 8.9 % (rule 4.3 %) and calls it wrong in 13 % (rule then 45 %). At an equal 3.5 % of mistakes let through it is 84
against 72 on acoustic and 85 against 85 on electric chords. The bar, written down first, was 10 points more without more
wrong verdicts: only the first half was met. **Both together**, the network deciding only where the rule has nothing
against a string: 70.1 % (bar 80 %), so missed as well. The simple rule stays in the first version.
A published network (Apache-2.0) was only tried on the learning players: 78 % of 69 strummed chords, 390 ms of one core for
each question. Part of its training data is for non-commercial use only, which our rule does not allow, so it was not measured further.

**The moment of a strike**, on the same held-back players, at the normal 60 ms. The table above was given the moment; here
the checker finds it itself.

| | Cases | On time called on time | No strike found | 80 ms late called late | 80 ms early called early |
|---|---|---|---|---|---|
| Electric scales | 2951 | 99.8 % | 0.1 % | 97 % | 100 % |
| Acoustic solos | 2084 | 97.4 % | 2.3 % | 96 % | 97 % |
| Acoustic strums | 1738 | **84.0 %** | 9.2 % | 77 % | 76 % |
| Electric chords, rolled slowly | 98 | **70.4 %** | 7.1 % | 59 % | 43 % |

For single notes this is good enough. For strums it was not: about 7 % of good ones would have been called early or late.
They are now timed by the network of section 4b. A strike that was left out is seldom marked right while something else rings (0.4 % of 1090 electric
and 3 % of 74 acoustic chords, 5 % of 213 solo notes), but in 6 of 34 acoustic cases while the same chord rings on.

**The chord's name without a song** (1217 acoustic chords): right 66 %, right root and family 14 %, another chord 18 %, no
name 1 %; electric (129) right 64 %; synthetic barre and open chords 99 and 93 %. It is a hint for the player, not a mark.

**Cost:** an answer needs the signal until 0.3 to 0.6 s after the beat and 3 to 7 ms of one core.

**MIDI:** in 200 simulated runs with notes up to 90 ms off, 7 % wrong and 5 % left out, every mark was exactly what was
done.

**Not measured:** laptop microphones, distorted signals, classical finger picking, a bass, and players at the unit.

## 4b. The strumming hand

**What is shown.** An arrow under each stroke, pointing the way the hand goes; thick with an accent, with a cross for a
damped stroke (a chuck); under it the counting ("1 and 2 and"), also where the hand passes the strings. Afterwards each
step of the pattern has one line: "4 of 4", "1 too many". Down and up are under "Down or up, as far as it can be heard", closed. Ten patterns are exercises (four bars of E minor):
all down, down and up, two waltzes, folk, campfire, rock, backbeat with chucks, off-beats, sixteenths. Each starts slowly; a good round is
followed by the next, two good ones make it 5 % faster. Any song with chords can be played with a pattern of its metre.

**What is heard.** A strum crosses the strings one after the other, within 24 to 37 ms as a rule. A network of our own (28,191
weights, `strokes.json`, 2 ms for each question) sees how the partials of each string of the known chord come up, and says: strum or
not, down or up, damped or not, and when. It is not told what the pattern expects. *The beat of a strum is its middle*,
between the first and the last string: against the beat of the recordings the middle is 4 to 9 ms off with the least
scatter, the first string 9 ms early, the last 20 ms late. A hand that comes to rest on the strings makes a sound too: what is
more than 9 dB softer than the strokes in their places (20 dB for a damped one), or hardly there, is no stroke. Over four rounds the same
step is added up, and only this sum gives the hint "may have sounded like an up stroke".

**What is said.** "The up on the "and" of 3 is missing" only when it was so in at least three of four rounds. What came in fewer
rounds is wrong for one in seven who played it right (below), so it stands under "What I am not sure about", closed until the player opens
it: "In round 2 I did not hear the up on the "and" of 3". Until then such a stroke is *not sure* everywhere: in the points,
the bars, the advice and while playing. "All strokes are there" is said only when nothing is in doubt, otherwise "I heard nothing that
keeps coming back wrong". A round without any sound was not played, and that is told. With fewer than three rounds the page says "I judge
strokes only when a part is repeated" and offers four bars.

**When sound is lost on the way.** A busy computer can drop pieces of the input. The first try in the browser told the
player "I did not hear the down on 2" about such a piece; now a stroke whose sound did not arrive is marked "not sure",
and the page says "Some of the sound was lost on the way".

**What it does not notice.** A damped sound between the strokes is a hand that lets go as a rule, so an accidental chuck
there is not named: in 17 of 96 clean performances of players 02 and 03 such a sound comes at the same place in three of four rounds. A second
sound at the place of a stroke may be a slow strum heard twice or a hand that lets go, so in a pattern with a
stroke on every step ("Down and up", "Rock") a stroke too many is no fault. When it comes in three of four rounds, a quarter of a step or more from
the stroke, it is a doubt: "In 3 of 4 rounds I may have heard two strokes on 2" (4 of the same 96). What may have been a weak stroke is not called missing. The
help of the page says this too, and that all of it was tried with recordings put together by us, never with somebody who practised with it.

**The bar, written down before the held-back players were used** (GuitarSet 02 and 03; they had served earlier questions of
this document, not this one): of clear strums that take 15 to 60 ms, at least 90 % right for down and for up, at most 2 % wrong; the
middle within 60 ms for 99 %. Limits were set on the learning players, each judged by a network that had not heard him:
over 0.8 is down, under -1.1 is up, between them not sure; that gave 72 % right and 0.6 % wrong for down, 75 % and 1.1 % for up.
So single strokes were expected to miss the 90 %. Four strums added up (limit 2) gave 91 to 100 % right and less than 0.1 %
wrong, drawn at random from one player's strums; a player's own four rounds are more alike than that.

**Result on the held-back players: missed for one stroke.** Way of the hand, by the sound alone:

| Clear strums of 15 to 60 ms | Strums | Right | Wrong | Not sure |
|---|---|---|---|---|
| Down | 214 | 76.6 % | 3.3 % | 20.1 % |
| Down: player 02 / player 03 | 60 / 154 | 48.3 / 87.7 % | 8.3 / 1.3 % | 43.3 / 11.0 % |
| Up | 44 | 65.9 % | 2.3 % | 31.8 % |

Only 17 % of the 1753 strums of these players have a clear order. Of all of them the network calls 37 % down, 23 % up, and is
not sure about 40 %. It also names a way for 56 % of those without a clear order, and there it is less to be trusted: of 1102
strums with some order 11 % of the named ways go against most of the strings, of 352 without any 40 %, close to a
guess. **So the page never judges one stroke by its way.**

**Over a repeated bar:** four bars in a row in which the player really strummed the same sixteenth at least three times, 198 steps.

| How the way is known | Steps | Right | Wrong | Not sure |
|---|---|---|---|---|
| Two clear strums or more, all the same way | 40 | 39 | 0 | 1 |
| These, and three strums or more with some order, all the same way | 129 | 113 | 2 | 14 |

In 18 steps the strums went both ways, and 14 times one was named; in 51 the way is not known, and 26 times one was named. Forty
certain steps are few: an error of several percent could hide behind the 0. So the way is a hint and no verdict, shown only when
the player opens it: "The stroke on 3 may have sounded like an up stroke; the pattern has it down." It never changes points or
tempo, and "could not be told" is said there too.

**Tried and taken out: a stricter sum.** One round adds at most 1.5 (now 6), three rounds must lean the same way, none may clearly
go the other. On the learning players this cost 22 of 165 right verdicts, for 1 wrong and 2 unfair ones less:

| Learning players | Right | Wrong | Not sure | Went both ways: one named |
|---|---|---|---|---|
| Simple sum (used) | 165 of 178 | 1 | 12 | 8 of 17 |
| Stricter sum | 143 of 178 | 0 | 35 | 6 of 17 |

**Sometimes down, sometimes up (2026-12-25).** When each way was clearly named in two rounds or more, the page says so instead of one of the two. In made
patterns of players 02 and 03, where the hand always goes one way, that comes in 4 of 537 steps, and none of these was told right
before. Most steps in which a player really changes the way still lean to one side for the network; this does not mend them.

In the both-ways steps all rounds lean one way to the network. Whether it errs or the order of the strings is a poor sign of the hand
cannot be told from these recordings.

**Time and damping**, all 1753 strums: 99.5 % found; half within 6 ms, 95 % within 22 ms, 0.2 % more than 60 ms off; 0.1 %
of the ringing ones taken for damped, all 421 made damped ones found. A guitar 15 cents out of tune, clipping, noise, hum or
another pick-up change little; at an input 46 dB softer 93 % are found. With spreads below 15 ms (made) the way is wrong in 8
to 15 %.

**Fast strums, under 15 ms (2026-12-25).** "Not sure" is better than a wrong name. The plain rule, to leave out what is faster than 15 ms, cannot be made:
the network says about 24 ms for a strum of 3 ms as for one of 60, and how fast the sound comes up differs just as little. So the four rounds
together have to be surer: their sum counts from 4 on (2 before). Chosen on the learning players, each judged by the network that has not
heard him; four strums of one player drawn at random, right / wrong in percent, the rest "could not be told":

| Limit of the sum | 3 ms | 6 ms | 10 ms | 15 ms | 25 ms | 40 ms | Clear ones as played |
|---|---|---|---|---|---|---|---|
| 2 (before) | 32 / 18 | 44 / 10.6 | 58 / 5.9 | 77 / 1.4 | 90 / 0.5 | 98 / 0 | 97 / 0 |
| 4 (used) | 13 / 6.0 | 21 / 2.9 | 34 / 1.1 | 57 / 0.3 | 76 / 0 | 92 / 0 | 86 / 0 |
| 6 | 4 / 1.2 | 7 / 0.5 | 16 / 0.4 | 34 / 0 | 56 / 0 | 81 / 0 | 70 / 0 |

When all four rounds are the same strum, their errors are the same too: then 17, 13 and 12 % are wrong at 3, 6 and 10 ms (29, 22 and 21 % before). A real hand is between the two.
In the made patterns of players 02 and 03 (used before, nothing set by them) the wrong hints fall from 34 to 14 of 533 steps, the right ones from 401 to 332.
04 and 05 were not asked. The tables above this paragraph on repeated bars were made with the limit 2.

**Mistakes in a pattern: how the rules were found.** Each performance is four rounds of one of the ten patterns at 60 to 160 beats a
minute, strums of 3 to 60 ms, with one mistake or none, through the same listener as the page. *Real is the sound; made
are the hand (each string moved to its time), the damped strokes and the accents.* Nobody has practised with it.

At first one strum was repeated in all rounds: of 103 clean performances of players 02 and 03, 31 got a remark, 19 of them only the hint about the
way, 12 "too many" or "missing" (12 different strums). Since then three or more strums of the same player and chord take turns,
and three causes seen on the learning players became rules (a hand that lets go, a slow strum heard twice, a weak stroke). Clean performances
with "All strokes are there", before and after:

| Players | Before | After |
|---|---|---|
| 00, 01: the rules were made on these | 29 of 45 | 45 of 45 |
| 02, 03: looked at before, nothing set by them (96 of 124 planned) | 58 of 96 | 85 of 96 |

Of the 11 left, 4 were a wrong habit and 7 a wrong remark about one round. The aim was 5 in 103; it was not reached.

**The last proof, written down before it was run.** GuitarSet 04 and 05 and Guitar-TECHS P3 have never been used here. With the
commit of this sentence, nothing changed afterwards, once: patterns of 04 and 05 with strums that vary (as above), counted as wrong
habits and wrong remarks about one round in clean performances, and each made mistake found or not; P3 has one channel
for all strings and no strums whose order is known, so it only serves the check of notes. Whatever comes out is written below.
**After this run 04, 05 and P3 are used up for practice mode:** no later version may call them unseen, and a next proof needs other
players. They stay unseen by the guitar-to-MIDI module only.

**Its result: not good enough to be trusted blindly.** 108 clean performances (52 of player 04, 56 of 05; 27 chords, each played
in four patterns, so they are not 108 separate cases):

| Told to somebody who played as written | 04 | 05 | Both |
|---|---|---|---|
| "All strokes are there" | 39 | 48 | 87 of 108 (81 %) |
| A wrong habit: a stroke is missing | 4 | 0 | 4 (4 %) |
| A wrong habit: more weight on the accent | 1 | 2 | 3 (3 %) |
| A wrong remark about one round | 8 | 6 | 14 (13 %) |

| Made mistake | Told right, at its place |
|---|---|
| A stroke missing in every round | 95 of 108 (the other 13 got a remark about fewer rounds) |
| A stroke missing in one round | 82 of 108 |
| A stroke too many in every round | 82 of 86 |
| A stroke that should be damped rings | 10 of 10 |
| No accent | 30 of 32 |

Without the three rules 62 of these 108 would have been told that all is there. Player 04 is worse than 05 (75 against 86 %), as 02 was
worse than 03 with the way of the hand: how well it works depends on the player.

**Since then only what keeps coming back is told unasked**, for strokes and also for single strings of a chord: three of four
rounds, or three of four strikes when a chord is struck again and again without a pattern (four times or more). Whether that is told was
then read from the whole page and not from one sentence: the kept answers of the listener were put into the real page, and every place that can say "wrong"
was read, while playing and afterwards (`test/practice-fair.test.ts` in `open-sound-studio`). Clean performances with nothing wrong said anywhere:

| Players | When | Nothing wrong said anywhere |
|---|---|---|
| 04, 05 | the last proof, once, before seeing them: the main sentence only | **87 of 108: the proven figure** |
| 04, 05 | worked out afterwards, with the rule made after seeing them; not proven | 101 of 108 |
| 02, 03 | after seeing them, as told before this rule | 81 of 96 |
| 02, 03 | after seeing them, with this rule | 88 of 96 |

What is left are wrong habits: 7 on 04 and 05, 4 on 02 and 03. The other 4 on 02 and 03 are one chord whose high E string is said not to
ring. That is true in two of the three strums that take turns there: the string's own pick-up shows it 35 to 45 dB below the others, although the notes of the
recording have it in the chord. Nothing was changed for it.

The price: a string or a stroke that fails once or twice is only shown when asked, and in a song without a pattern a chord that comes fewer than
four times is still told at once.

**A sound that is as loud as a stroke is no missing stroke (2026-12-25).** Of the 37 strokes of players 04 and 05 that were wrongly called missing, 26 had
a sound of ordinary loudness at their place, which the network took for no stroke; 7 were too soft, and at 4 nothing was heard. Since then what
is at most 6 dB softer than the usual stroke makes that stroke "not sure", whatever the network says. An accent that is no louder is a
hint now and no advice: 3 of the 42 clean performances with accents were told so wrongly. Told unasked, with the same kept answers of the listener, before and after:

| Players 04 and 05 | Before | After |
|---|---|---|
| Played as written: "a stroke is missing" | 4 of 108 | 0 of 108 |
| Played as written: "more weight on the accent" | 3 of 108 | 0 of 108 (a hint) |
| A stroke really missing in every round, told at its place | 95 of 108 | 90 of 108 |

On 02 and 03 the wrong "missing" went from 2 to 0 of 96. **The 6 dB were chosen after seeing players 04 and 05, and the others were known before: none of
these figures is a proof.** Every player of the recordings whose strokes are known (00 to 05) has been looked at. The proof on players whom nobody has seen is
open and needs new recordings.

**In the browser, in real time**, through the audio input with the delay measured first, on a computer busy with other work, each
performance altered (hum, noise, too loud, quiet, another pick-up, 15 cents out of tune, or as recorded). Clean performances only, after seeing the players:

| Player | Page | Clean | "All strokes are there" | Nothing comes back wrong | Sound was lost, the rest is right | Something wrong |
|---|---|---|---|---|---|---|
| 02 | before this rule | 30 | 25 | - | 3 | 2, both the same hand and pattern |
| 03 | with it | 39 | 20 | 13 | 5 | 1, the chord with the silent string |

With player 03 all 9 mistakes made in every round were told right, at their place. Of 10 made in one round only, or by the way of the hand, none was
told unasked, as the rule has it.

**What it takes to say more.** Recordings of people who practise with it. Until then the rules stay as they are; nothing more is tuned on these players.

**P3**, an electric guitar in twelve pieces of music, notes and chords by its one channel: of 245 strikes with room around them 86 % were told as on time,
8 % not found, 6.5 % early or late; the scales of P2 had 99.9 %. Music is harder than scales, and its labels may be off too; that
cannot be told apart here. Of 14 strikes left out while another note rang, one was called right. The help of the page says that it is less sure with fast real music.

**The tuner** on open strings taken from the music (295, players 00 and 02): 90 % named, half within 2 cents, 90 % within 5 to 6;
5 % were taken for another string.

**The warm-up asks for each way (2026-12-25).** Players differ much (48 against 88 %). The player strums four times down, then four times up when asked,
which gives a truth that no recording has. The middle between the two is taken off the limits and kept for each input. It is refused
when the two means are too close, or when more than one of the eight strums lies on the side of the others. Tried with strums of players 02 and 03
drawn at random from patterns (harder than eight slow ones in a row; 750 tries):

| Refused when | Refused | Right, wrong, not sure afterwards |
|---|---|---|
| Never, nothing learned | 0 % | 61.1, 5.8, 33.1 % |
| The means are close (before) | 19 % | 65.5, 5.3, 29.2 % |
| Also when more than one strum strays (used) | 31 % | 66.6, 5.0, 28.4 % |
| Also when a single one does | 46 % | 68.3, 4.8, 26.9 % |

The rows are about different players, since those who are refused are left out: for the players of the last but one row it was 64.9, 4.8 and 30.3 %
without learning. So the warm-up makes few strokes surer and none safer. **Whether it is worth its time is decided with real
guitars** (section 4c, point 4); if it is not, it goes out. Nearly a third refused is a lot for a beginner, so a refusal is no fault and asks for nothing: the page says
"Down and up sound much alike here, so I leave them out. All else is marked as usual: just play", and Start plays at once. For this input nothing is said of down
and up until a later warm-up, which nobody has to do, finds them apart. Whether slow strums on request do better can only be tried with real
guitars; with enough players, by their own choice, they would also be data to train on.

**A recording by choice (2026-12-25).** With a pattern chosen and the guitar heard, the page offers "Start and record", and above the button says what
is recorded and what the file holds. It records that one run: all the sound of the input from the count-in to the end or the first pause, at most
five minutes. Afterwards the page draws it with a line for each stroke that was asked for. It is only in the memory of the page and gone when the player
throws it away, plays again or leaves; saving writes one file on the player's own computer. Nothing is sent, and there is no server.
The page does not play it back: any program that plays sound files does.

The file is a WAV (48 kHz, one channel, 16 bits, as the audio device gave it), named after the pattern. Its comment is JSON: `settings` (pattern, beats in a minute, the delay
from the eight clicks, what the warm-up learned or that it was refused), `strokes` (seconds in the file, way, damped, accent, and the pitch and string of each note)
and `missing` (seconds that did not arrive). It has no name, date, song title or device. *The times and ways are those that were asked for, not what the hand
did*: whoever measures with it needs a player who says that he played so, or a film. A microphone also records what is said in the room; the page says so.
How such a file is given to the project is not decided; there is no place for it, and the page does not ask for it.

**From where the truth comes.** GuitarSet was recorded with a pick-up that has one output for each string, so the order of the
strings is measured, not guessed. Of 1129 strums with four strings or more on the learning players 45 % have a clear
order (strings and times correlate by 0.9 or more, at least 5 ms from first to last), 51 % have none, 4 % no clear start.
Only clear ones count. For 98 % of them the order agrees with the labels of the data set. The checker gets
the sum of the six outputs only. **Made, not played:** the spreads of 3 to 60 ms (each string of a real strum moved to its
time), damped strokes (real strings cut short, with some scrape), patterns with mistakes (real strums put one after
the other) and the changes of sound. **Not known:** electric guitars, because no recording at hand tells the order of their strings; the
way of the pick on single notes, for which there is no truth in any recording at hand; it is not judged.

## 4c. What only a real guitar can show: the first day

1. Does the level of a real input fit ("Good" on the meter) without turning knobs? Does the meter say so when it does not?
2. Eight clicks: is the delay the same in three tries, within 10 ms? And after the browser was closed?
3. Tuning: does it agree with a tuner that is trusted, on all six strings, old and new ones?
4. Strumming step: is the guitar learned at the first try? Does it help or harm afterwards (play once with, once without)?
5. "Down and up", slowly: does the page ever hint at a wrong way, and how often is it not sure? With a pick, with the thumb, with
   a nail. Then the strums whose strings go both ways: film the hand, and see whether the network or the order of strings errs.
6. Real chucks. Those of the tests were made by a computer and are the least certain part.
7. Accents: does a player who feels that he plays one hear it named?
8. An electric guitar, clean and distorted; the unit's dry signal; a laptop's microphone with an amplifier in the room.
9. A string that does not ring, on purpose: is it named, and is a good chord never called wrong?
10. Is it pleasant? What does a beginner not understand on the page before the first run?

## 5. The coach

After a run the first rule that finds at least three cases, in half of the places where it could show, speaks:
one chord change late; one string of a chord silent; late where the hand jumps; one finger behind; the whole run ahead of
or behind the beat; else the worst bar; else faster. It names what happened with its numbers, one thing to do, two bars as a
loop and 75 % of the tempo. Two rounds with 90 points or more: 5 % faster; two below 60: 10 % slower. A song or exercise
comes back after 1, 3, 7, 16 and 35 days. A day's plan is about 12 minutes: a warm-up, what is due, something new.
Progress stays in the browser, with export to a file. No account, no streaks, no reward for repeating what is already good.

## 6. Levels of difficulty

A song has one full version. *First beat only* keeps what falls on the first beat of a bar, *every beat* what falls on whole
beats; what stays is held until the next note. Later: only the lowest and highest note of a chord, power chords for
barre chords, one hand alone. The level of a song (1 to 5) is set by hand now; later from tempo, number of shapes, changes in
a bar, barre chords and jumps.

## 7. Songs

Only the original melody is used, in our own arrangement under GPL-3.0-or-later. Every date was looked up, not only
remembered; before a song ships, its source print is looked at once more. The two marked ones exist.

| Level | Piece | For | Why it is free |
|---|---|---|---|
| 1 | Ode to Joy (made) | both | L. van Beethoven, Ninth Symphony, 1824 |
| 1 | Twinkle, Twinkle (Ah! vous dirai-je, maman) | both | French tune, printed 1761; with words 1774 |
| 1 | Frère Jacques | both | French, manuscript about 1780, printed 1811 |
| 1 | Amazing Grace (made) | both | Tune "New Britain" 1829; words J. Newton, 1779 |
| 2 | Jingle Bells | both | J. L. Pierpont, 1857; today's chorus known by 1898, author unknown |
| 2 | Silent Night | both | F. X. Gruber, 1818, printed 1833 |
| 2 | Auld Lang Syne | both | Words R. Burns 1788; with this tune 1799 |
| 3 | Greensleeves | both | English, registered 1580 |
| 3 | Minuet in G | both | C. Petzold, about 1720; in a notebook begun in 1725 |
| 3 | Canon in D (chords, then melody) | both | J. Pachelbel (died 1706), printed 1919 |
| 4 | Study op. 60 no. 1 | guitar | M. Carcassi (died 1853), about 1836 |
| 4 | Prelude in C | both | J. S. Bach, 1722 |
| 4 | Für Elise (first part) | keyboard | L. van Beethoven, 1810, printed 1867 |
| 5 | Gymnopédie no. 1 | both | E. Satie (died 1925), 1888 |

Left out on purpose: the tune of Scarborough Fair that everybody knows was taken down from a singer in 1947, and the known
guitar figure of House of the Rising Sun is a modern arrangement. Exercises of our own: changes between G, C and D and the C
major scale (both made), Em-Am, first barre chord, power chords, down and up strums, off-beats, five-finger patterns,
thirds, broken chords.

## 8. The unit, later

Its screen can show the chord now and next with the beats until then, large enough for the floor, and the result as three
numbers. Footswitches while practising: again from the start of the loop, slower, faster, next section. This needs one
new message in the editor protocol and nothing in the sound engine.

## 9. Steps

Effort is an estimate in working days, tests and model records included.

| Step | What the player gets | Needs | Effort |
|---|---|---|---|
| 1 | Keyboard: play along by MIDI with exact marks, coach, progress | **built** without a click to play to, and with 2 songs; nobody has played it yet | 1 day for the rest |
| 2 | Guitar by any audio interface: tuner, notes and chords marked, eight clicks, ten strumming patterns | **built**, tried with recordings only; section 4c on the first day with a guitar | after that day |
| 3 | Backing: drums, bass and keys from the library | WebAssembly host for C sounds; sounds as unit files | 4 days |
| 4 | Own songs: from the studio's own form **built**; MIDI, MusicXML, tablature and proposed fingering | the reader for tablature files (section 2) | 5 days |
| 5 | The unit as interface, offset measured by itself, guitar tone from the song | USB audio of the unit | 3 days |
| 6 | 14 songs, name of a chord played freely | | 5 days |
| 7 | The unit's screen and footswitches | a protocol message | 3 days |

**Dependency:** the unit's USB audio is not proven on a real unit. I2S0, which links it to DSP 1, is not wired in the
simulator, and the pins and framing on the DSP's side are open (open-helixlt-firmware, `docs/open-questions.md`). Until
then the mode works with any audio interface.

**Model:** unit FU-SND-PRACTICE, requirements REQ-SND-900 to 925, 932, 973 to 976, 653 and 654. The microphone permission is
asked for only after a sentence says why; the signal is kept in memory only, never sent, and written to a file only by the player's own button; the figures of
section 4 become limits of a test on synthetic strings. The credit for the recordings from which the weights
were learned is in `docs/third-party.md`.

## 10. Risks, and what was decided

| Risk | What is done |
|---|---|
| Good playing marked wrong: the most common complaint about such programs | Three answers instead of two, "not sure" costs nothing; right notes called wrong: below 1 % so far; a button "I played that right" |
| Good strums called early or late: was about 7 % | The network hears the middle of the strum: 0.2 % more than 60 ms off |
| Up and down confused: 2 to 3 % of clear single strokes, more of unclear ones | A hint over three rounds or more, never in points or tempo |
| One silent string among notes an octave apart is hard to hear | The page names the chord and the strings it is not sure about; about a third of such mistakes can still pass |
| Distorted or loud signals, laptops' microphones | Dry signal asked for; a check of the input before the first run. Not measured yet |
| Imported songs under copyright | They stay on the player's computer; the page cannot share them |
| Too much of a game | Points for a run only; short sessions; no streaks |

What was decided:

- **Strumming** uses a small network of our own (28,191 weights). It was trained on recordings of GuitarSet (CC BY 4.0), whose
  credit is in `docs/third-party.md`. Without it strums have no reliable time and no way.
- **The published network** with weights under Apache-2.0 is not used: it is not needed, and part of its training data
  is for non-commercial use only.
- **Keyboard and guitar** are both built.
- **The simulated unit** is called "Trial unit", which is unlike the name of the Practice tab.

Not decided: the reader for tablature files (MPL-2.0, section 2). Its licence would allow it; it is not built in.
