# Continuous integration

`.github/workflows/ci.yml` runs on every push to `main` and on pull requests, with
`permissions: contents: read`. Jobs:

| job | what |
|---|---|
| `rust` | `cargo fmt --check` on this workspace's own packages (not the siblings' path dependencies), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` with the pinned Faust on Rust 1.94.0 (`RUST_VERSION` in the workflow) |
| `studio` | Sound Studio, on Node 22: `scripts/lint.sh ts` (`npm ci`, then `npm run check`: formatting and lint with Biome, `tsc` strict with no allowed errors, the vitest tests). It needs emsdk 4.0.23, which also compiles the library's sounds in C for the page, and three programs, which it builds itself: Faust for this computer (`tools/faust-sir/build.sh` of open-sharc-toolchain) and as WebAssembly (`tools/faust-sir/build-wasm.sh`), both from the source that `source.sh` there pins and kept in a cache, and `soundc` of this repository. `SOUNDC` names the last one. Sounds in C are compared with the simulated unit (`DSP_RENDER` and `ENGINE_LDR`, from `scripts/unit-tools.sh`) and with the module on the PC (Python with numpy and scipy). All these tests fail in CI without their tools |
| `studio-native` | Sound Studio as a native app on Linux, on every run, with `studio/tools/native-lane.sh`: the tests of its Rust part, the app around the page that `studio` has tested, the check that it names no folder, and `tools/native-check.mjs`, which starts it, writes and builds a sound, adds it to the trial unit and records what it plays, on a sound server of its own. The script runs the same way on a developer's computer. The job has not run on GitHub yet |
| `studio-app` | That Sound Studio can be built as a native app on Windows and macOS (both processors), weekly and by hand: the page that `studio` has tested, packed by `tauri build` through `tools/nopaths.mjs`, which then checks that the app names no folder of the computer that built it. Nothing is uploaded, and nothing starts the app here: nobody has tried it on these systems. On Linux the job `studio-native` builds and starts it. It has not run yet |
| `deny` | `cargo deny check licenses bans sources` against `deny.toml` (this repository's licence allow-list) |
| `model` | builds the engineering-model-go CLIs at a pinned commit and runs `model/generate.sh` (validation at the model's tier) and uploads the rendered documentation as the artifact `model-docs` with the sibling models in a workspace file (engineering-model-go at `EMG_COMMIT`; engdoc is the gate); then the code health steps: `enghealth scan --fail-on-error` at tier product (every file 10.0 or covered by the committed baseline `model/health-baseline.json`, ADR-SND-HEALTH-BASELINE) and `enghealth check` of the change against its base revision |
| `model` (Quint steps) | `ENGQUINT=run|both model/generate.sh`: before the validation `engquint check` checks every behavior machine of the model (the committed modules `model/generated/quint/*.qnt` must match the model, drift fails; each invariant is simulated with `quint run` on every push, and also proved to depth 10 with `quint verify` (Apalache, Java 21) on the weekly and manual runs); the toolchain is the engine's pinned Quint 0.33.1 and Apalache 0.62.4 (`scripts/install-quint-toolchain.sh` of engineering-model-go at `EMG_COMMIT`); the evidence `model/test-results/quint-formal.json` feeds the trace |
| `library` | the tests of the sound library, `scripts/library-tests.sh` (ADR-SND-CI-LIBRARY). On a push or pull request: the sounds that the change can affect, that is a sound with changed files of its own, every sound that uses a changed file of `library/lib`, and every sound that a changed test checks. A change of what builds the sounds (`crates/soundc`, `crates/sound-dsp`, `crates/soundpack`, the compiler's commit) is tried on one sound of each group of the library; the weekly run takes the rest. Each sound is also built by soundc and measured on the simulated DSP, and the modules that play an item of the user's library play on the simulated unit, with the engine image and dsp-render of `scripts/unit-tools.sh` (cached by the commits of their sources). A test whose tool is missing fails: the script sets `TESTS_REQUIRE_TOOLS=1` (`library/test/needs.py`); without it, a run of the tests by hand skips such a test and ends with a list of them. Builds Faust with the SIR backend from open-sharc-toolchain (cached) |
| `kani` | weekly and manual: `scripts/kani.sh --check` (Kani 0.68.0); records the run with `engkani record` and fails when `model/generated/kani/results.json` differs from the committed record; `scripts/lint.sh kani` says in a second, before a commit, whether the record still fits the sources |
| `library-parts`, `library-complete` | every sound of the library, in eight parts (`scripts/library-tests.sh part K 8 OUT`, `library/test/parts.py`); then the tests that need sounds of several parts, and the check that every test has passed and every sound was tested and proven |
| `lint` | the other steps of `scripts/lint.sh` |
| `fuzz`, `coverage` | 60 s of each fuzz target; line coverage, which is a report and not a gate |

## Sibling repositories

The workspace and the model depend on the sibling repositories, which are public. The action
`.github/actions/neighbours` checks all of them out next to this one, for every job: the compiler at `TOOLCHAIN_REF` at the top of
`ci.yml`, the firmware at its newest main, the simulator and the SDK at the commits that the firmware pins. It needs no key and no
token, and no job uses a secret, because anyone can open a pull request here. For the same reason every
action of others is named by its commit, with the version beside it, and each tool has a fixed version.

Cargo builds are cached with `Swatinem/rust-cache`.

## Known to fail

On 28 December 2026 these are red, or known to be wrong without a test.

| Check | Where it runs | Why |
|---|---|---|
| `model`, validation | every push | REQ-SND-093 to 096, 115, 141 to 143 and 933 are not approved and wait for the project owner. The job stops here, so what comes after it does not run |
| `rig_played.py`, the 36 rigs on both simulated DSPs (REQ-SND-143, not met) | by hand, about 14 minutes a rig | 28 are as on this computer. In four, `harmony`, `modern`, `octavefuzz` and `slide`, DSP 2 misses 2 blocks when the rig is loaded. In six, `modern`, `octavefuzz`, `organ`, `reggae`, `swells` and `synthbass`, a snapshot differs by up to 6.4 dB in loudness (2 allowed) or 10.4 dB in an octave (3 allowed). A large part is what sounded before: the simulated unit keeps echoes and slow movements, and here each snapshot starts afresh. With the same past the loudness of the first snapshot of four of them is within 0.6 dB; for the later ones that is not proven. The script gives a rig 600 s, which was too short on our computer; these runs had 7200 s |
| `test_on_dsp`, five effects | weekly, and on a push that changes one of them | on the simulated DSP they differ from the PC by a little more than the limit; rounding is enough to explain it, a fault of the compiler is not excluded |
| `filterpluck` | the same | a click of 7.0 dB where 6 is allowed |
| `test_joined_checks_that_the_string_was_not_stopped` | the same | guitar to MIDI plays a short wrong note when a string is stopped right after a hammer-on |
| no test of its own yet | | guitar to MIDI: a joined note (hammer-on, slide) on the low E string can come up to 43 ms late, or not at all, where 32 ms is meant |
| `shelf.test.ts` at every place (`SHELF_EVERYWHERE=1`) | by hand, an hour | in the workshop, one borrowed part changes the loudness by 2.8 dB at one of all the places that are offered, where 1.5 is allowed: "Press the peaks" from Studio Compressor, in the first sound of the guitar |
| the browser tests in Firefox | by hand | a press right after the page Unit opens can be lost, so a whole round often shows one red of this kind; the press works the second time |
| `clicks.test.ts` at every place (`SHELF_EVERYWHERE=1`), the first ten parts | by hand, some hours | in the workshop a change can bend the sound 2.0 to 12 times as sharply as it bends without the change, where 2 is allowed, and that can be heard as a click. While something moves a control: "Time" of Filter Delay, Pitch Delay and Echo Room, "Size" of Tiled Room and Gated Reverb, "Root" of Chord Resonator, "Width" of Twin Filter. When the control "Distortion" of "A distortion" (on the shelf under "Rough") from Transistor Clean is turned up; it starts at 0, and the sound gets up to 20 dB louder. When Tight Distortion or Transistor Metal gets a way back |
| `clicks.test.ts` at every place, three parts | by hand, some hours | only the time limit of 120 s: Focused Lead, Stage Phaser and Scale Harmony pass when they get more time |
| `clicks.test.ts` at every place (`SHELF_EVERYWHERE=1`), ten other parts | by hand, some hours | in a sound without keys, do not choose a key as the mover of a borrowed part's control: the page offers it, but it does not work. "Go back to what worked" brings the sound back |
| `standard.test.ts` with every sound (`LIBRARY_EVERY=1`) | by hand | no sound tried has no input and one output; probably a gap in the test, which leaves out the beginning for the keys then |

The five effects are named in the project's [status](https://github.com/labeth/open-helixlt/blob/main/docs/status.md).

## When

Every push to `main` and every pull request: the short jobs. Weekly, by hand on a branch (`workflow_dispatch`)
and before a piece goes to main: all of them (ADR-SND-CI-MINUTES). These jobs are new on GitHub: until
the first complete green run there, a red one can be a fault of the workflow.

The run of every sound is divided among several machines. A test that needs several sounds together is skipped by the
parts and runs in `library-complete`, with the costs that the parts have measured.

By hand: `library/test/guitar_breakages.py` breaks the drives, amplifiers and cabinets in 264 ways and counts how many
the tests of the sounds notice; it passes from 90 % on. On 28 December 2026 it was 242, or 91.7 %; before the tests of the
tooltips were added on that day, 235. Those tests were written when it was known which breakages had got through, and three
of their rules were changed after a first measurement (the reasons are in `library/test/tooltips.py`). Each rule holds for
every sound with the same words, not for one breakage.

The policy test `workflow_files_parse` fails if a workflow file is not valid YAML, because GitHub then runs nothing.

## Signing

For Linux, Windows and macOS there is the source of Sound Studio and how to build it (README.md). Ready-made programs come when
somebody has tried them on their system. Whether they will be signed is not decided.

| System | What a player sees without it | What it takes |
|---|---|---|
| Windows | SmartScreen: "Windows protected your PC"; More info, then Run anyway | Artifact Signing of Microsoft, $9.99 a month (who may enrol depends on the country), or SignPath Foundation, free for projects under an OSI licence, with the foundation named as the publisher |
| macOS | The app is stopped; System Settings, Privacy & Security, Open Anyway | Membership in the Apple Developer Program, about $99 a year; signing and notarizing are included |
| Linux | Nothing | Nothing |

Prices looked up on 2026-12-23.
