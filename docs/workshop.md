# Help with programming a sound

The Create page of Sound Studio is made for somebody who has never programmed. It shows a sound as a picture of its parts, lets every
part be heard, and changes the sound by words of the ear. There is one document behind it, the Faust text: each press in the picture is a
small change of that text, and Undo is the undo of the text. The code lives in the sibling repository
`open-sound-studio` (`src/workshop`).

## What is on the page

| What | How it works |
|---|---|
| **A start that sounds** | Two beginnings (a guitar sound, an instrument for the keys) and six small sounds to look into. Each plays at once and has at most seven parts, all of them explained. The kinds for those who write code stand behind one line |
| **What goes in, what comes out** | The picture begins with the guitar or with the key and ends with what is heard. Dotted lines go from the key to the parts that take the pitch, the strength, or on and off from it: nobody has to work out a pitch |
| **Picture and code** | Picture, both, or code; the choice is kept. Beside the picture the lines about the sound (name, licence) are folded |
| **What should change?** | Words such as Darker, An echo, Softer start. Each gives up to three ways, with one sentence and the code that it writes. "Hear it" changes nothing; "Take it" writes it and marks it in picture and code |
| **Parts of other sounds** | "Borrow a part from another sound" opens a shelf: the parts of the library's Faust sounds, in groups named after what one hears, with a search. Each thing is one box with its kinds from dark to bright, and what is typed is looked for in all groups. A part that bends the wave has a slider for how hard it is pushed, and begins as hard as it is in an amplifier. "Hear it" puts the part into the open sound, as loud as the sound was; beside the shelf stand both waves. "Take it" writes the part with all that it needs, its knobs as sliders, and the name of the sound, its author and its licence |
| **Moved by** | On a slider: a slow wave, how hard one plays, which key, the time since the key went down, or a pedal moves the number between two ends that can be set. The picture shows a dotted line from what moves to the part |
| **More ways to build** | For the part that is chosen: a second way beside it with a mix; a way back, so that what comes out goes in again; and one box made of some neighbours, with a name and the sliders that one chooses |
| **What it costs** | Beside each way: how much of a DSP of the unit it takes, for an instrument also for each key |
| **Your own parts** | "Keep it for other sounds" puts a part of the open sound on the shelf under "Yours", with all that it needs, its knobs as sliders and the name of the sound that it is from. It stays in the browser, goes into any sound where it fits, and can be saved and opened as a file. A file is checked field by field and compiled before it is taken, and it says that somebody else made it |
| **Too big for the unit** | The sizes of the parts of the sound are added up, each as often as it runs. Above what the unit has for one sound, the page says so and names the part that needs the most. A part without a measured size does not count, so the word can come too late, but not without a reason |
| **It does not die away any more** | Nine seconds are played after a short phrase. When they stay as loud, the page tries whether less of what goes in again makes the sound fade, and offers that as "Let it fade". A sound that hums by itself is left alone |
| **Courses** | A fuzz, an echo and a voice for the keys, in five steps each. A step is done with the buttons that are always there; the page marks them, sees when it is done, and says what has happened. What is marked is always in sight, in both themes |
| **The mark "changes go here"** | A change goes after the part or on the wire that is chosen, else to the end. A second tone goes beside the first, so that it passes through the same parts; an echo or a room of an instrument goes after all keys. The mark and the line above the words say so as soon as the word is pressed |
| **Listening on a wire** | Each wire shows its signal and is a button. It is as loud as the whole sound, never louder, and never above 0.7. A wire that carries a number shows the number, or from where to where it moves, and plays nothing |
| **Inside a key** | The voice of an instrument opens like any part. The Tine Piano and the Twin Analogue have a named part for each thing that a key does; the others are explained by the words for the library's functions |
| **What a part does here** | Its two wires, measured: a tenth of a second when it bends the wave or holds back a range, two seconds when it repeats, trembles, rings on or fades in |
| **The loudness** | When a change makes the whole sound louder or quieter by 4 dB or more, the page says why. One press brings the old loudness back: it turns the last volume of the sound, or puts one at the end |
| **The buttons of a part** | Hear it without, move it, remove it with the lines that only it needed |
| **Numbers** | A slider with a name, a unit and words for its two ends. "Make it a knob" writes the control for the unit. Times are in milliseconds; the code counts them in samples |
| **Coming back** | A page that is opened again says which sound it goes on with, and has "New sound" beside it. A saved sound plays when it is opened. A pressed key stops the tune, and the listen bar says so |
| **Mistakes** | What is wrong in plain words, and a button for each remedy with which the compiler accepts the text. "Go back to what worked" is always there, and the last sound that worked goes on |

## Rules

- The studio changes the text only where the player pressed something, by the smallest change.
- A sentence about what a part does *here* is said only when it was measured before and behind it. General words come from
  `words.ts`, `libwords.ts` and `instwords.ts`; a part of the player's own is explained by its comment. A comment that begins with a name in quotes
  and a colon, `// "First valve": warms the tone.`, gives the part that name in the picture.
- A change is offered only when it was tried with the compiler (mistakes) or is tested at every place of both beginnings (changes by
  ear). `test/workshop/ways.test.ts` in `open-sound-studio` measures that each does what its word says: darker has less top, longer rings longer.
- In a loop, how much comes back cannot be turned to 1 or more, where the sound would grow without an end.
- In a loop that "Around again" writes, what comes back goes through a limiter and is multiplied by at most 0.95, whatever stands
  in the loop. It begins so that each round is quieter than the one before, also behind a distortion.
- `tools/shelf.mjs` makes the shelf with the index of the library (`npm run index`). What cannot be taken out with one signal or two
  going in and no fewer coming out is not on it. A part that makes two signals of one goes to the end of the sound, and the page
  says so.
- A moved number stays between its two ends, and those stay in the range of the slider.

## Limits

- Sounds in C have no picture, and lend no parts.
- What a part of the shelf costs is shown beside it. Until the sizes are measured again for its new text, the page says that nobody has measured it. The voices of the instruments are not on the shelf.
- Something can move a number only where it can change while the sound plays: not the length of an echo, nor a count.
- A part of one's own is in the sound that it was made in. It cannot be put into another sound yet.
- Up to seven parts stand in the picture one by one. A larger sound is drawn as at most five groups that open. A group is named after
  the kind of work in it ("Bend the wave", "Room") or after the one part that matters, and the picture says what it was measured to do;
  no two have the same name. `groups.test.ts` holds all sounds of the library to that.
- Four or more wires out of one part are drawn as one thick wire. It carries the wave of the first; "Show all 8" draws each.
- The waves of a large sound take several seconds to appear.
- Parts are joined by their order. There are no wires that are dragged.
- The words are in English only.
- What a change costs is known for each piece alone (`costs.ts`, measured with "Check the size"). Inside the voice of an instrument
  it can be less, so the page says "up to" there. No figure was checked on a unit.
- No beginner has tried it yet.
