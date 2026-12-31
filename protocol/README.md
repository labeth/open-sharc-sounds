# What the studio and the unit both read

The unit's host program (`open-helixlt-firmware`, `host/crates/ohfw-app`) and Sound Studio (`open-sound-studio`) run their tests
against these same files, so that the trial unit and the unit cannot drift apart.

- `every-function.json`: presets, as the unit writes them, that use every function of a footswitch and of a
  pedal. The host's test fails when the unit has a function that is not in it; the studio's test reads and
  writes them and compares field by field.
- `figures.json`: figures that a file may or may not say: of a control lowest, highest, default, step and whether they
  are taken; versions with their three numbers, none when the version is refused. Read by the tests of the one
  reader in Rust (`crates/soundpack/src/module.rs`), which the unit uses too, and by `figures.test.ts` and `version.test.ts` in
  `open-sound-studio` (`test/`).
- `editor.json`: requests of the editor protocol in their order, on a unit without sounds, with what the unit
  answers and tells. One step a line. A field is a kind and its value; `id`, `sha`, `size` and `data` are those of a
  file in `test/files` of `open-sound-studio`, `keep` and `kept` a number that the unit chose. An `item` of a
  `preset` is the id of such a file: the first 32 hex digits of its SHA-256. Asked of the host program by
  `host/crates/ohfw-app/src/editor/tests/shared.rs` and of the trial unit by `test/trialunit.test.ts` in `open-sound-studio`.
  The trial unit does not know `PARAM_SET`, `BLOCK_SET` and `DRIVE_MODE`, which the studio never sends.
