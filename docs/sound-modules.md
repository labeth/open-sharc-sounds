# Sound modules (contract v1)

A sound module is one effect, instrument or tool that a user adds to or removes from a unit over
USB without a firmware update. The base firmware holds the update service, the engine core and the
library manager; **every sound is a module**, the factory ones included. Source: Faust (default) or C. The same Faust UI description
draws the module in Sound Studio and on the unit's screen, so a new module needs no UI code.

Status: contract for the first implementation. Change it here first, then in every user of it.

Nothing has run on a unit yet, so there is **no backwards compatibility**: old formats, preset
layouts, protocol messages, compiled-in blocks and the old editor are replaced and deleted, not
kept beside the new ones. No shims, no version fallbacks.

## 1. Pipeline

    name.dsp --faust--> code + UI JSON --soundc--> name.ohx --USB (OHEP upload, kind 8)--> library
    preset refers to the module by item id --host--> RES_* message (kind 4) --> DSP loader --> node

No server takes part. Compiling runs on the user's computer (native app, or in the page).

## 2. File: magic `OHSX`, item kind 8

The container, chunk framing, `LICN` and `META` are those of formats.md. Little-endian. Chunks:

| chunk | content |
|---|---|
| `MXHD` | `u32 abi` (1), `u32 n_in`, `u32 n_out` (each 0..4), `u32 n_params` (0..40), `u32 class` (§3), `u32 events` (bit k = EV_ kind k of the engine's block.h), `u32 state_int`, `u32 state_ext` (32-bit words), `u32 cycles` (measured, per 32-sample block), `u32 cycles_bound` (sharc-wcet; 0 = no bound), `u32 code_words48`, `u32 emits` (bit k = EV_ kind k the module sends, §4), `u32 flags` (bit 0 experimental, §6; bits 1..2 size: 0 normal, 1 large, 2 unit, 3 refused; bit 3 = unfinished, §6; other bits zero), `u32 ir_samples` (the most samples of an impulse response it plays, §4; 0 = all, or it plays none), `u32 block_samples` (0 or 32 = default 32-sample block; 16 = 16-sample block), 1 reserved zero word |
| `PARM` | per parameter: `f32 min, max, default, step`, `u32 flags` (bit 0 smooth, bit 1 integer, as PF_*; bit 2 tempo, bits 3 and 4 data item, bit 5 holds its level, §4). No value is above 8 000 000; step, span and a lowest value other than 0 are at least 0.000001; at most 8 000 000 steps: beyond that the 32-bit floats of screen and engine give no finite or no exact number |
| `UIJS` | UTF-8 JSON, the UI tree of §4. At most 24 KiB; every reader refuses more |
| `DSPX` | the DSP image of §5 |
| `PRES` | optional: the sound's presets, the JSON of `name.presets.json` (§4); soundc embeds it. At most 24 KiB and 128 presets; every reader refuses more |
| `SRCF` | optional: the Faust or C source, so that a shared sound can be opened and changed |
| `SIGN` | optional: `u8[32]` Ed25519 public key, `u8[64]` signature of a SHA-256 digest: over the bytes `OHSX-SIGN-1`, then every earlier chunk in file order as tag (4 bytes), `u32` size, data (no padding). Always the last chunk |

Every chunk comes once, but for the second `DSPX` of a whole-unit module. What the limits of a file are stands in
`crates/soundpack/abi/limits.toml`, `[file]`.

Module identity is the item id (first 16 bytes of the file's SHA-256). `META` also carries
`module` (a stable reverse-DNS style name such as `org.openhelix.drive.warmth`), `version`
(semver, each of its three numbers at most 65535; they decide what is newer, what follows after `-` or `+` does not count) and `tags` (with commas and no spaces between them). Experimental and size are only in `MXHD` `flags`, so that the unit and the studio read them from one place. A preset stores item id, module name and version. If the id is missing, the host offers
the same module name with the same major version; otherwise the block is bypassed, shown as
missing, and its parameters are kept. Deleting a module lists the presets that use it first.

Items reach the library in two ways: an upload from Sound Studio, or files copied to the unit's USB
drive (`/SOUNDS`, `/IRS`, `/MODELS`), which needs no program on the computer. Both run the same
checks before an item can be used, and a file that fails is listed with the reason. The drive never
shows the firmware partitions (ADR-SND-DRIVE-MODE).

The unit's library holds three kinds of item: modules (8), impulse responses (2) and neural amp
models (1). The last two are the user's own data, played by modules (an impulse-response cabinet, a
neural amp). Drum kits, wavetable sets and block preset banks are gone. A pack is only a file for
sharing: Sound Studio unpacks it and uploads the items one by one.

## 3. Classes

`1` drive, `2` amp, `3` cab, `4` dynamics, `5` eq (filters too), `6` modulation, `7` delay, `8` reverb,
`9` pitch, `10` synth, `11` keys, `12` drums, `13` utility, `14` MIDI source (guitar to MIDI).

## 4. Faust conventions and UI

- 48 kHz, 32-sample blocks, single precision. Inputs and outputs: effects 1->1, 1->2 or 2->2;
  instruments 0->2.
- `declare name`, `author`, `license` (SPDX id), `version`, `description`, and
  `declare helix_class "drive";` (a class name of §3), `declare helix_module "org...";`.
- Every control has a label, a real range, a musical default, and `[unit:...]` where it has one.
  Order with two-digit prefixes, `[01]` to `[99]`: Faust sorts them as text, so `[10]` comes before
  `[2]`. `soundc` refuses a group whose prefixes have not all the same length; one digit alone, as
  in Faust's own libraries, sorts well. `[style:knob|menu{...}|radio{...}|led|numerical]`,
  `[scale:log|exp]`, `[tooltip:...]`, `[hidden:1]` have their usual Faust meaning.
  `checkbox` = switch, `button` = momentary (a footswitch can hold it).
- The first six controls in order are the unit's six knobs on page 1, the next six page 2, and
  so on. A meter takes a place too, so in its group it is ordered after the controls: it must not push
  one off its knob. `soundc` refuses a meter before a control of the same group. A top-level group (`hgroup`, `vgroup`, `tgroup` tab) starts a new page. Put the controls
  a player uses most first; at most 40.
- `hbargraph`/`vbargraph` are meters, at most 4: in `UIJS` `p` is the meter's index 0..3, with its own
  `min` and `max`. The module reports them once a block with the import `mod_meters(v, n)`; the engine
  sends the host the value of largest magnitude of every 50 ms (gain reduction is negative).
- A control is known by its name: to a preset, a knob and a MIDI map. Where the same label stands in
  several groups, each gets the names of its groups in front, `Low Level` and `High Level`, as many as
  it takes, from the inside out; a label that stands once stays as it is. Two of one label in the same
  group are refused, and so are two of `tempo` or `legato`, which are known by their names. The voices
  and `effect` share a control that is the same in both. The unit's screen shows 12 characters;
  soundc names two controls that look the same there.
- Instruments use Faust's polyphony names `freq`, `gain`, `gate` and optional `bend`, `mod`,
  `sustain`; `declare nvoices "8";`. soundc generates the voice allocator and its events. A control
  of these that stands in several groups is written in each. `key` is the number of the note (0 to 127)
  in place of or beside `freq`, and `vel` or `velocity` the velocity from 0 to 127 in place of or beside
  `gain`; each gets its own unit.
- The number of voices may also stand in Faust's list, `declare options "[midi:on][nvoices:8]";`. The
  line of its own counts if both are there, and a difference is reported. A number over 16 is cut to 16
  with a message; 0 is no instrument. `[midi:on]` needs nothing. Any other entry of the list, and a
  `[midi:...]` of a control that the unit does not follow, is ignored with a message, as is a program
  with `freq` and `gate` that asks for no voices. The studio reads and says the same.
- Polyphony: `bend`, or any control of the voices with `[midi:pitchwheel]`, follows the pitch wheel:
  in semitones if its default is 0, as a factor for the frequency if it is 1, and
  within its range; another default is refused. A stolen or retriggered voice gets `gate` 0 for one block and
  keeps its state (the sound must not click). A new note takes the voice that plays it already, else a
  silent one, else the oldest released one, else the oldest held one; the lowest note that a key or the
  pedal holds keeps its voice while another one can go. `nvoices` 1 is last-note priority, with an optional
  `legato` control. `effect = ...` runs once after the voices; it takes as
  many channels as a voice gives, or a mono voice feeds each of its inputs, or its one input gets the sum
  of a stereo voice, as in Faust's own polyphony. Silent voices may be skipped.
- Drum kits (no `nvoices`): a control 0..1 with `[midi:key N][hidden:1]` is not a parameter: soundc
  maps note N to it and sets it to the velocity (0..1] for one block, then 0. Several keys per
  control and several controls per key are allowed. `[midi:ctrl N]` follows EV_CONTROL N.
- MIDI sources call the import `mod_emit_event(kind, a, n)`, at most 16 events per block (more are
  dropped and counted). The engine delivers them in the same block to later nodes of the part the
  host routed the source to, on the same DSP, and reports them to the host, which sends MIDI out and
  forwards them to nodes on the other DSP. Earlier nodes of the part get them in the next block, the
  emitter never. On bypass, removal or a graph change the engine sends ALL_OFF downstream: it
  releases the notes and the pedal, and the next note begins without a bend. The host places a source and the instrument it plays on
  one DSP when they fit.
- Data items: an integer control with `[resource:ir]` or `[resource:model]` is a choice of library item.
  `PARM` flag bit 3 (impulse response) or bit 4 (model) marks it, both renderers show the item's name,
  a preset stores the item's id, and the host loads the item and writes its resource id to the
  parameter (0 = none). The module reads it with the import `mod_resource(id, kind, &words)`.
  An item costs time on the DSP by its shape (the model's layers), not by its file;
  an impulse response adds one figure, whatever its length: `limits.toml` lists the cycles for each
  shape the engine accepts. For a response that is `ir` and `ir_wait`, the wait for memory that the FIR
  accelerator uses at the same moment. A DSP plays five responses at most (`ir_nodes`). The
  host adds them to the module's own when it places a preset or the player chooses another item, and
  refuses, with a message, what does not fit; the item in use stays. A shape that is not listed is
  refused when the file is added. The studio counts the same way. soundc measures a module
  with a model control empty. It measures one with an impulse response control empty and with the
  longest response it plays, says both, and refuses it if the second is more than the first plus the
  figure in `limits.toml`: so the module's own figure plus the item's always covers it.
  The host sends an impulse response whole and does not change it. A module that plays only its start
  fades its own end and declares the most samples it plays, `declare helix_ir_samples "1920";`; the
  unit and the studio then show, for example, "40 of 200 ms used".
- A mono sound (one input) behind a stereo one: drives, amplifiers and every sound with a model take the
  mean of both sides, as the real ones have one input, and run once; their block is marked "mono". For
  drives and amplifiers without a model the player can set the block's input to "Stereo (runs twice)":
  it then runs once for each side and costs twice; the choice is stored in the preset and offered only
  where it changes something, with its cost, and refused with a message where it does not fit. All other
  mono sounds (cabinets, equalisers, dynamics, modulation...) run once for each side, so that stereo
  stays. The unit, the studio and the cost shown follow the same rule.
- A whole-unit module has one `MXHD`: its sizes and cycles are the larger of the two parts, `n_in` is that
  of part 0 and `n_out` that of part 1. Each part keeps the limits by itself. Only C sources can be
  whole-unit modules.
- A module that handles notes or other events must declare them (`events`): soundc refuses one that has an
  event function and declares none, because the engine would never call it.
- Sequencer: the engine keeps the step sequencer (patterns, chains, swing) and sends each step as
  EV_NOTE_ON to the nodes of the drum part, so any drum module can be played by it. Default lanes:
  General MIDI notes 36, 38, 42, 46, 45, 50, 39, 37.
- C modules: `name.c` defines `const blk_class module_class`; `name.ui.json` is its Faust-style UI
  JSON; metadata is `declare key "value";` lines in the top comment.
- Maths: soundc maps the C functions Faust calls (sqrt, exp, pow, log, log10, tanh, sin, cos) to the
  toolchain's fast versions where those are faster (errors and ranges: open-sharc-toolchain
  docs/libm.md; soundc makes the edges of the ranges safe).
  `declare helix_math "exact";` keeps the C library's.
- Smoothing: soundc marks sliders smooth unless `[smooth:0]`; do not add `si.smoo` to a slider
  that only needs block-rate ramps.

- Holding: a switch that lets the sound go on by itself, such as a freeze, has `[hold:1]` on its
  `checkbox`; soundc sets flag bit 5 in `PARM`. While such a switch is on the
  unit does not take the sound for one that grows out of control.

- Tempo: a module that syncs declares `nentry("tempo[hidden:1][unit:bpm]", 120, 20, 300, 0.1)`.
  The label is exactly `tempo`. It is a parameter (it counts towards the 40) but is on no page and
  in no preset; soundc sets flag bit 2 (tempo) in `PARM`, and the engine writes the transport's
  tempo to it when a node is added and whenever the tempo changes, without a ramp. Hosts never
  write it. The module has one integer menu labelled `Sync`: 0 Off (the ms or Hz knob is used), then
  sorted by length 1/16T, 1/32., 1/16, 1/8T, 1/16., 1/8, 1/4T, 1/8., 1/4, 1/2T, 1/4., 1/2, 1/1T,
  1/2., 1/1 (1..15). For an LFO the note is one period.
- State: soundc puts every delay line or table of 4096 words or more in external memory, then the
  largest remaining ones until the internal state is at most 4096 words per node. The internal
  arena (about 28K words) is shared by all nodes of a DSP. External reads are slow at scattered
  addresses: use few reads per long line, and keep modulated lines short.
- Presets: `name.presets.json` beside the source, `{"v":1,"module":"org...","presets":[{"name":
  "...","params":{"<label without metadata>":value}}]}`. Unlisted controls take their default;
  labels are unique within a module.

`UIJS`: `{"v":1,"name","class","pages":[{"title","items":[{"p":index,"label","widget":
"knob|slider|menu|radio|switch|button|meter|number","unit","scale":"lin|log|exp","choices":
[["label",value]],"tip"}]}],"look":{"color":"#rrggbb","icon":"name"}}`. Both renderers must draw
every widget; an unknown widget is drawn as a knob. Labels: up to 12 characters fit the unit.

## 5. DSP image (`DSPX`) and loader

All `u32` words. The loader treats the image as untrusted.

| word | |
|---|---|
| 0..15 | `0x4F485831` ("OHX1"), abi, total words, CRC-32 of the words after word 15, code instructions n, data words d, bss words b, relocation count r, import count m, `blk_class` offset in data, state_int, state_ext, n_in, n_out, n_params, events |
| code | n x 48-bit instructions packed as 3 x 16 bits, padded to a word |
| data | d initialised words |
| relocations | r x 2 words: `type << 24 \| target << 20 \| section << 16` (target/section: 0 code, 1 data/bss, 2 import; for an import the low 16 bits are its index in the image's import list), then the word offset; the addend is in the field |
| imports | m words: ids of the append-only import table (`crates/soundpack/abi/imports.txt` here: one ELF symbol per line, id = position; the firmware generates its table from it): engine helpers, math, softfloat |

The class structure is the engine's own `blk_class` (block.h), so a loaded module behaves as a
built-in block: parameter ramps, bypass, events, meters. New engine type ids: 0x4000 + resource
id; `blk_find` returns the loaded class.

- Code is copied to an internal code arena shared by the modules of a graph (one copy per
  module, however many nodes use it) and dropped with the graph. A full arena is no-memory.
- Before use the loader checks the magic, abi, CRC, every size, every relocation offset and
  target, import ids, and that the class and its pointers lie inside the module.
- Format limits: 16384 instructions, 16384 words of data and bss, 28672 words of internal and 1M words
  of external state, 65536 words per image. soundc's limits for normal modules are lower (§6).
- Resource memory holds a whole preset of modules, impulse responses and models twice (the playing and
  the next preset): at least 512K words per bank and 32 resources per bank.
- Another model or impulse response is chosen with a new graph, never by a parameter of the playing one:
  its preparation may take longer than a block.
- Fast change is a requirement. While a preset plays, the host loads the one the player is most
  likely to choose next into the other bank, in the background. Targets, to be measured in the
  simulator: at most 20 ms of silence when the preset is already loaded; when it is not, at most 100 ms
  for DSP images of up to 32 KB in total and 300 ms for one image of the largest size, storage read
  included; 500 ms for a preset with an impulse response of more than 64K words (a room of up to 3 s),
  while the playing preset sounds on. Only the `DSPX` chunks are read for this, not the source, screens or presets. The playing preset sounds until the next one is ready, then fades; no clicks.
- The engine image holds no sound blocks: only the graph, transport, mixer nodes (gain, pan,
  strip), tuner, looper, metronome and the module loader. The old block classes, their type ids,
  `proto/blocks.toml` rows, assembly kernels and profile go as their module replacements land.
  Fast kernels worth sharing (FIR, neural amp, oversampling) stay as imports. The freed internal
  code memory becomes the module arena.

## 6. Safety on the unit

1. soundc refuses a module over its limits (code, state, cycles), unless the user builds it as
   "experimental" (shown on the unit).
   All internal memory of a sound is its state: the unit and the studio add up the size that the file
   names. soundc refuses a module that asks mem_alloc for more of it, experimental or not.
   The DSP has no memory protection, so soundc also refuses a module when its check cannot show that
   each memory access stays inside the module's own memory, for any input, parameter value and event
   (sir-bounds of open-sharc-toolchain over the compiled code; what a module is given and what the
   engine's functions ask of it is in `crates/soundc/c/contract.txt`, `imports.c` and `items.h`). An
   access that may leave its array but stays inside the module's state only makes the sound wrong: it
   gives a warning, and the module is built. A write to an input signal, an event or the transport
   (`g_tp`) refuses the module too: they belong to others. The messages name the control or the line; `soundc prove
   FILE...` runs this check alone and lists every place of both kinds. The check
   accepts an index that is limited at the place of its use: `if (i < SIZE)`, `& (SIZE - 1)`, `% SIZE`, min and max on the
   integer. It does not accept a stored index that is only wrapped after its use, nor a limit put
   on the float before it is converted. Faust limits its tables and delays itself.
   A check that does not finish within its limit of steps refuses the module as well.
   The check is made against mistakes. That it found no fault is not a proof that there is none. It
   helps only with modules built by a soundc that you trust. A file carries
   no proof of it: a module from someone else is as trustworthy as the one who built it. Building it
   again from the source it carries makes the check your own.
   A *large* module (`declare helix_size "large";`) may use up to all the time and
   memory that the engine and the nodes in every graph (output gains, strips) leave on one DSP. It is a normal module, not
   "experimental": all checks apply. It is meant for instruments such as a piano. The host gives it a
   DSP to itself, DSP 1 by default, and the effects after it run on DSP 2. The studio and the unit
   show its size, and that it needs its own DSP, before it is added.
   A *whole-unit* module (`declare helix_size "unit";`) uses both DSPs and leaves no room for other
   sounds. Its file has two `DSPX` chunks, part 0 for DSP 1 and part 1 for DSP 2, built from one
   source in which the constant `helix_part` is 0 or 1. The outputs of part 0 reach the inputs of
   part 1 over the link; nothing flows back. Both parts get every event and control, in the same order,
   so that both make the same voice allocation and each plays its share. The host loads, switches and
   removes both parts together: if one is refused, neither runs. The level, tuner and master volume of
   the unit keep working.
   The room for modules on each DSP is one set of numbers, in `crates/soundpack/abi/limits.toml`: per
   DSP the cycles, code and memory left beside the engine, the limit of a normal module, which must
   fit beside the engine on either DSP, the limit of a large one, which must fit on either DSP in
   the smallest graph, and the limit of a drum kit: 150 000 cycles, so that a guitar's drive,
   amplifier and cabinet fit beside it. soundc, the studio and the host all read it; none has a
   figure or a sum of its own, so a module that soundc accepts can be placed in a preset. Engine and modules are counted the same way: the most cycles measured under
   stress, plus the same margin (a DSP is full at 90 % of a block). Static bounds are a check, not the
   budget. Tuner, looper and metronome count only while they are in use. The looper and the
   metronome start only when they fit beside the sounds and the other tools in use; if not, the host
   refuses them with a message. The tuner always starts: the unit is silent while it is open, so when it
   does not fit, the host bypasses the sounds on its DSP, starts it when their fade is over, and on
   closing gives every sound the state it had before. Target: at least 230 000 cycles free on DSP 1 and 215 000 on
   DSP 2 with all three off.
   Work outside the
   audio path (`idle`) does not count: the engine calls it after every other block, one sound at a time in turns, and
   the host's messages go on in between. More calls come only when `idle_cycles` (`limits.toml`) are left before
   the next block. soundc refuses a
   module whose single call takes longer. On a full DSP the calls come rarely, so a module must sound right
   with one call in 16 blocks (measured with eight such sounds on a DSP), and must not depend on more.
   The stack is shared by the engine and the sounds: soundc adds up a module's deepest call path, imports
   included, refuses recursion and calls it cannot follow, and refuses a module over `stack_words`
   (`limits.toml`): the stack less the engine's own deepest use with nested interrupts, less a reserve of
   256 words. The engine keeps a mark at the end of the stack, checks it after each module's call, and
   treats a damaged one as a stop of the DSP caused by that module.
   Two marks, which mean different things and can both be set. *Experimental* (bit 0 of `flags`, only by the
   build option): built without one of the checks above; it may click or disturb other sounds. *Unfinished*
   (bit 3, by `declare helix_unfinished "1";`): it passed every check, but does not reach its goals yet;
   its description must say what does not work. soundc checks an unfinished sound like any other. The unit
   and the studio show each mark by its own name; the studio asks before adding either, with the reason.
2. The host adds up `cycles` before it builds a graph and refuses an overload with a message. It
   refuses a module with `cycles` 0 (not measured) unless the module is experimental; the unit shows an
   experimental module without a figure as "load unknown".
3. The engine watches each block's time: a module that overruns repeatedly is bypassed and
   reported. So is one that gives out NaN or infinity, which would spoil every filter after it for
   good: its outputs are silent for that block. A DSP that stops is rebooted by the host's watchdog
   without the last module added.
4. Holding footswitch 1 at power-on starts without user modules (safe start).
5. An unknown signing key is shown before install. Signing says who made a sound, not that it
   does no harm.
6. The unit itself checks the form of a file, the time its blocks take, and whether what comes out is a
   number; it shuts the outputs when they are far too loud. The check of the memory accesses (1) is made by `soundc` when a sound is built; the
   unit cannot see whether that was done. None of this says what the program does: a sound runs on the DSP
   with all rights there, and can stop it, be loud or turn these checks off.
   The studio says so before it adds a sound of somebody else, and signs nobody else's code as the player's.
   A sound waits on the unit until the player says yes to that one file. The studio says it for the player only for
   a file that it built from the library's or the player's own source, or after its own question.

## 7. Provenance

The project is GPL-3.0-or-later. Third-party code may be used under any licence that GPLv3 can
include (permissive, LGPL, GPLv3, GPLv2 "or later"; not GPLv2-only, non-commercial or unlicensed),
with its notices kept and its source recorded in third-party.md. This covers Faust library functions
too. A module's `license` names the licence of the whole module, so one with GPL code in it is GPL. Circuit behaviour may be
modelled from public schematics, papers and component data. Model parameters may
also be fitted to measurements of recordings under a free licence that allows changed versions
(CC0, CC BY), with the recording, author and licence credited in the source and in third-party.md: a
few numbers per quantity (tuning, level, decay), never audio, wave tables or stored spectra. From recordings in
the public domain or under CC0, a table may also hold fitted figures of single partials (level and decay), with the
script and the checksums of the recordings beside it (ADR-SND-FITTED-PARTIALS). Names are our own and generic: no
maker's product names, in file names, labels, comments or descriptions. No vendor models, impulse
responses, presets or parameter values. Cabinets are generated by our own models.
