# Third-party code and formats

## soundconv (Rust dependencies)

| name | version | licence | origin | use |
|---|---|---|---|---|
| serde_json | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json | reading `.nam` and RTNeural JSON |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde | (dependency of serde_json) |
| itoa | 1.0.19 | MIT OR Apache-2.0 | https://github.com/dtolnay/itoa | (dependency of serde_json) |
| memchr | 2.8.3 | Unlicense OR MIT | https://github.com/BurntSushi/memchr | (dependency of serde_json) |
| zmij | 1.0.23 | MIT | https://github.com/dtolnay/zmij | (dependency of serde_json) |

No code is copied into the repository; these are crates.io dependencies.

## Formats read for interoperability (no code copied)

| format | documentation | notes |
|---|---|---|
| NAM `.nam` model JSON | https://neural-amp-modeler.readthedocs.io/en/latest/model-file.html; weight order from NeuralAmpModelerCore loaders (MIT, Steven Atkinson) | `crates/soundconv/src/nam.rs` |
| RTNeural model JSON | RTNeural `RTNeural/model_loader.h` (BSD-3-Clause, Jatin Chowdhury) | `crates/soundconv/src/rtneural.rs` |
| AIDA-X model JSON keys (`in_skip`, `in_gain`, `out_gain`, supported shapes) | AIDA-X `src/model_variant.hpp`, `src/aidadsp-plugin.cpp` (GPL-3.0, AidaDSP) | same |
| RIFF/WAVE, WAVE_FORMAT_EXTENSIBLE | Microsoft Multimedia Programming Interface and Data Specifications 1.0; WAVEFORMATEXTENSIBLE docs | `crates/soundconv/src/wav.rs` |
| SPDX licence expressions | SPDX specification 2.3, annex D | `crates/soundpack/src/licence.rs` |

## Sound Studio

Sound Studio (the web page, native app, npm packages, WebAssembly helpers and HX Stomp RAM-run
support) lives in the sibling repository `open-sound-studio` and keeps its own third-party list in
`open-sound-studio` (`docs/third-party.md`).

## sound-ref / sound-dsp (ported code)

Algorithms ported from GPL-3-compatible projects. The Rust reference (`sound-ref`) follows the
original operation order; the SHARC kernels (`sound-dsp`) follow the reference. The copyright
notices of the sources apply to these ports.

| piece | source (version) | licence | copyright | files here |
|---|---|---|---|---|
| Huovilainen ladder filter (`Huov`), fast clamped tanh, fastexp | sst-filters `include/sst/filters/VintageLadders.h`, sst-basic-blocks `include/sst/basic-blocks/dsp/FastMath.h` (main, 2026-11) | GPL-3.0-or-later | Copyright 2019-2025, various authors (Surge Synth Team); model by A. Huovilainen, original implementation V. Lazzarini (CSound5) | `crates/sound-ref/src/port.rs` (`Ladder`), `crates/sound-dsp/asm/blocks/ladder.s` |
| Tone stack coefficients (component values of three passive stack styles; analog-to-digital formulas) | Guitarix `trunk/src/LV2/faust/tonestack.dsp` (master, 2026-11) | GPL-2.0-or-later | Copyright Hermann Meyer, James Warden, Andreas Degert and Guitarix contributors; component values from CAPS (Tim Goetze), after D. T. Yeh and J. O. Smith, DAFx 2006 | `crates/sound-ref/src/port.rs` (`Tonestack`), `crates/sound-dsp/asm/blocks/iir3.s`, `crates/sound-dsp/c/lightamp.c` (`la_tonestack`, the same formulas in C) |
| Triode transfer table (Koren model, grid-current and plate solves) and tube stage structure (`tubestageF`) | Guitarix `trunk/tools/tube_transfer.py`, `trunk/src/faust/guitarix.lib` (master, 2026-11) | GPL-2.0-or-later | Copyright (C) 2009, 2010 Hermann Meyer, James Warden, Andreas Degert; (C) 2011 Pete Shorthose; model after N. Koren (Glass Audio 1996) | `crates/sound-ref/src/port.rs` (`Triode`, `TubeStage`), `crates/sound-dsp/asm/blocks/tube.s`; used in `crates/sound-dsp/c/lightamp.c` with the generated `la_data.c` (12AX7 table) |

The NAM, RTNeural/AIDA-X and Dattorro/Simper/RBJ algorithms in sound-ref are our own
implementations of published descriptions (cited in the source files), not copied code.

## library: drives, amplifiers, cabinets, dynamics, equalisers (methods, no code copied)

Written for this repository from published equations; no code, tables, captures or impulse responses of
others are used. The sources are cited at the top of `library/lib/guitar.lib` and per family in
`library/CATALOGUE-guitar.md`.

| method | publication | files |
|---|---|---|
| antiderivative antialiasing of waveshapers | Parker, Zavalishin, Le Bivic, DAFx-16; Bilbao, Esqueda, Parker, Valimaki, IEEE SPL 24, 2017 | `library/lib/guitar.lib` |
| half-band all-pass filters | Valenzuela, Constantinides, IEE Proc. G 130, 1983 (coefficients computed from the design formulas) | same |
| tone network | Yeh, Smith, DAFx-06; checked against our nodal analysis in `library/test/blocks.py` | same |
| compressor gain computer | Giannoulis, Massberg, Reiss, JAES 60(6), 2012 | `library/dynamics` |
| shelves and bells | Bristow-Johnson, "Audio EQ cookbook"; Simper, 2013 | `library/lib/guitar.lib`, `library/lib/filter.h` |

## library: modulation, delay, reverb, pitch, filters, utilities (methods, no code copied)

Written for this repository from the publications below. No code, coefficients or impulse responses of others
are used; tables of numbers were computed from the design formulas. `library/CATALOGUE-fx.md` names the
source of each sound.

| method | publication | files |
|---|---|---|
| moving delay lines, plate reverb | Dattorro, "Effect Design", JAES 45(9) and 45(10), 1997 | `library/lib/fx_line.lib`, `library/modulation`, `library/reverb/plate.dsp` |
| feedback delay networks and their decay | Jot, Chaigne, AES 90, 1991; Gardner, "Reverberation Algorithms", 1998 | `library/lib/fx_reverb.lib` |
| allpass diffusers and comb reverbs | Schroeder, "Natural Sounding Artificial Reverberation", JAES 10, 1962 | same, `library/reverb/lofi_reverb.dsp` |
| first reflections by image sources | Allen, Berkley, JASA 65, 1979 | `library/reverb/room.dsp`, `hall.dsp` |
| echo density | Abel, Huang, AES 121, 2006 | `library/test/fx_reverb_test.py` |
| spring reverb by stretched allpasses | Valimaki, Parker, Abel, JAES 58, 2010 | `library/reverb/spring.c` |
| convolution in partitions | Gardner, JAES 43, 1995; Wefers, "Partitioned Convolution Algorithms", 2015 | `library/reverb/irverb.c` |
| a large transform in two steps | Bailey, "FFTs in external or hierarchical memory", J. Supercomputing 4, 1990 | `library/reverb/irverb.c` |
| Fourier transform without sorting | Stockham, AFIPS 28, 1966 | `library/lib/fourier.h` |
| shifting the peaks of a phase vocoder | Laroche, Dolson, IEEE WASPAA, 1999 | `library/pitch/chord_shifter.c` |
| splices at the best fit | Roucos, Wilgus, ICASSP, 1985 | `library/lib/fx_pitch.lib` |
| state-variable filters | Zavalishin, "The Art of VA Filter Design"; Simper, 2013 | `library/lib/fx_tone.lib` |
| ladder filter | Valimaki, Huovilainen, Computer Music Journal 30(2), 2006 | same |
| saw without aliases | Valimaki, Huovilainen, IEEE SPM 24(2), 2007 | `library/lib/fx_osc.lib` |
| half-band and analytic all-pass filters | Valenzuela, Constantinides, IEE Proc. G 130, 1983 | same, `library/modulation/frequency_shifter.dsp` |
| crossover | Linkwitz, JAES 24, 1976 | `library/utility/band_splitter.dsp` |
| rotating speaker | Smith, Serafin, Abel, Berners, DAFx, 2002 | `library/modulation/rotary_speaker.dsp` |
| formants of vowels | Peterson, Barney, JASA 24, 1952 | `library/lib/fx_tone.lib` |

<!-- dependency table: generated from Cargo.lock, do not edit below -->

## Rust dependencies (Cargo.lock)

| crate | version | licence | source |
|---|---|---|---|
| `allocator-api2` | 0.2.22 | MIT OR Apache-2.0 | https://github.com/zakarumych/allocator-api2 |
| `anyhow` | 1.0.105 | MIT OR Apache-2.0 | https://github.com/dtolnay/anyhow |
| `arbitrary` | 1.5.0 | MIT OR Apache-2.0 | https://github.com/rust-fuzz/arbitrary/ |
| `arraydeque` | 0.5.1 | MIT OR Apache-2.0 | https://github.com/andylokandy/arraydeque |
| `autocfg` | 1.5.1 | Apache-2.0 OR MIT | https://github.com/cuviper/autocfg |
| `bitflags` | 1.3.2 | MIT OR Apache-2.0 | https://github.com/bitflags/bitflags |
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 | https://github.com/bitflags/bitflags |
| `bumpalo` | 3.20.4 | MIT OR Apache-2.0 | https://github.com/fitzgen/bumpalo |
| `cadical` | 0.1.16 | MIT | https://github.com/mmaroti/cadical-rs/ |
| `cc` | 1.15.0 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | https://github.com/rust-lang/cfg-if |
| `cranelift-assembler-x64` | 0.134.4 | Apache-2.0 WITH LLVM-exception |  |
| `cranelift-assembler-x64-meta` | 0.134.4 | Apache-2.0 WITH LLVM-exception |  |
| `cranelift-bforest` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-bitset` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-codegen` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-codegen-meta` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-codegen-shared` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-control` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-entity` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-frontend` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-isle` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime/tree/main/cranelift/isle |
| `cranelift-jit` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-module` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-native` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `cranelift-srcgen` | 0.134.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `crossbeam-utils` | 0.8.23 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| `egg` | 0.10.0 | MIT | https://github.com/egraphs-good/egg |
| `env_logger` | 0.9.3 | MIT OR Apache-2.0 | https://github.com/env-logger-rs/env_logger/ |
| `equivalent` | 1.0.3 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/equivalent |
| `find-msvc-tools` | 0.1.18 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs |
| `fnv` | 1.0.7 | Apache-2.0 OR MIT | https://github.com/servo/rust-fnv |
| `foldhash` | 0.1.5 | Zlib | https://github.com/orlp/foldhash |
| `foldhash` | 0.2.0 | Zlib | https://github.com/orlp/foldhash |
| `futures-core` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-task` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-util` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `getrandom` | 0.4.4 | MIT OR Apache-2.0 | https://github.com/rust-random/getrandom |
| `gimli` | 0.33.0 | MIT OR Apache-2.0 | https://github.com/gimli-rs/gimli |
| `hashbrown` | 0.15.5 | MIT OR Apache-2.0 | https://github.com/rust-lang/hashbrown |
| `hashbrown` | 0.16.1 | MIT OR Apache-2.0 | https://github.com/rust-lang/hashbrown |
| `hashbrown` | 0.17.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/hashbrown |
| `hashlink` | 0.10.0 | MIT OR Apache-2.0 | https://github.com/kyren/hashlink |
| `heck` | 0.5.0 | MIT OR Apache-2.0 | https://github.com/withoutboats/heck |
| `indexmap` | 2.14.2 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/indexmap |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | https://github.com/dtolnay/itoa |
| `jobserver` | 0.1.36 | MIT OR Apache-2.0 | https://github.com/rust-lang/jobserver-rs |
| `js-sys` | 0.3.107 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| `libc` | 0.2.191 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc |
| `libm` | 0.2.16 | MIT | https://github.com/rust-lang/compiler-builtins |
| `log` | 0.4.35 | MIT OR Apache-2.0 | https://github.com/rust-lang/log |
| `mach2` | 0.4.3 | BSD-2-Clause OR MIT OR Apache-2.0 | https://github.com/JohnTitor/mach2 |
| `memchr` | 2.8.3 | Unlicense OR MIT | https://github.com/BurntSushi/memchr |
| `memmap2` | 0.9.12 | MIT OR Apache-2.0 | https://github.com/RazrFalcon/memmap2-rs |
| `num-bigint` | 0.4.8 | MIT OR Apache-2.0 | https://github.com/rust-num/num-bigint |
| `num-integer` | 0.1.47 | MIT OR Apache-2.0 | https://github.com/rust-num/num-integer |
| `num-traits` | 0.2.19 | MIT OR Apache-2.0 | https://github.com/rust-num/num-traits |
| `once_cell` | 1.21.4 | MIT OR Apache-2.0 | https://github.com/matklad/once_cell |
| `pin-project-lite` | 0.2.19 | Apache-2.0 OR MIT | https://github.com/taiki-e/pin-project-lite |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | https://github.com/dtolnay/proc-macro2 |
| `quanta` | 0.12.6 | MIT | https://github.com/metrics-rs/quanta |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | https://github.com/dtolnay/quote |
| `r-efi` | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | https://github.com/r-efi/r-efi |
| `raw-cpuid` | 11.6.0 | MIT | https://github.com/gz/rust-cpuid |
| `regalloc2` | 0.15.3 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/regalloc2 |
| `region` | 3.0.2 | MIT | https://github.com/darfink/region-rs |
| `rustc-hash` | 2.1.3 | Apache-2.0 OR MIT | https://github.com/rust-lang/rustc-hash |
| `rustversion` | 1.0.23 | MIT OR Apache-2.0 | https://github.com/dtolnay/rustversion |
| `saturating` | 0.1.0 | MIT | https://github.com/breeswish/saturating-rs |
| `serde` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| `shlex` | 2.0.1 | MIT OR Apache-2.0 | https://github.com/comex/rust-shlex |
| `slab` | 0.4.12 | MIT | https://github.com/tokio-rs/slab |
| `smallvec` | 1.16.6 | MIT OR Apache-2.0 | https://github.com/smallvec/smallvec |
| `stable_deref_trait` | 1.2.1 | MIT OR Apache-2.0 | https://github.com/storyyeller/stable_deref_trait |
| `symbol_table` | 0.4.0 | MIT | https://github.com/mwillsey/string_interner |
| `symbolic_expressions` | 5.0.3 | MIT OR Apache-2.0 | https://github.com/productize/symbolic-expressions |
| `syn` | 2.0.119 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `target-lexicon` | 0.13.6 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/target-lexicon |
| `thiserror` | 1.0.69 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 1.0.69 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/dtolnay/unicode-ident |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://github.com/bytecodealliance/wasi |
| `wasm-bindgen` | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen |
| `wasm-bindgen-macro` | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| `wasm-bindgen-macro-support` | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| `wasm-bindgen-shared` | 0.2.130 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| `wasmtime-internal-core` | 47.0.4 | Apache-2.0 WITH LLVM-exception |  |
| `wasmtime-internal-jit-icache-coherence` | 47.0.4 | Apache-2.0 WITH LLVM-exception | https://github.com/bytecodealliance/wasmtime |
| `web-sys` | 0.3.107 | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| `winapi` | 0.3.9 | MIT OR Apache-2.0 | https://github.com/retep998/winapi-rs |
| `winapi-i686-pc-windows-gnu` | 0.4.0 | MIT OR Apache-2.0 | https://github.com/retep998/winapi-rs |
| `winapi-x86_64-pc-windows-gnu` | 0.4.0 | MIT OR Apache-2.0 | https://github.com/retep998/winapi-rs |
| `windows-link` | 0.2.1 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.52.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.61.2 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-targets` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_aarch64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_aarch64_msvc` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_i686_gnu` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_i686_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_i686_msvc` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnu` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows_x86_64_msvc` | 0.52.6 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `yaml-rust2` | 0.10.4 | MIT OR Apache-2.0 | https://github.com/Ethiraric/yaml-rust2 |
| `zmij` | 1.0.23 | MIT | https://github.com/dtolnay/zmij |

## Sound library: measurements

No recording and no sample data is in the repository. Practice-mode weights and songs live in
`open-sound-studio` (see `docs/third-party.md` there).

| source | licence | use | files here |
|---|---|---|---|
| Salamander Grand Piano V3, Alexander Holm, https://archive.org/details/SalamanderGrandPianoV3; the user names the archive | Public domain: "As of 4.3.2022, this is now public domain!" (the author, https://rytmenpinne.wordpress.com/sounds-and-such/salamander-grandpiano/). The copy that was measured carries CC BY 3.0; the credit stays, as thanks | The curves of the grand piano (stiffness, level and decay over key, frequency and velocity) are regressions over partials measured in these recordings; one table holds level and decays of the single partials of 30 notes, fitted at five velocities at once, another the stiffness of 14 wound strings. The script names the file and its SHA-256 | `library/keys/piano.c`, `library/keys/piano2.c`, `library/keys/piano-partials.h`, `library/keys/piano-wound.h`, `library/keys/piano_partials.py` |
| GuitarSet, Q. Xi, R. Bittner, J. Pauwels, X. Ye, J. P. Bello (ISMIR 2018), https://zenodo.org/records/3371780 | CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ | Scores of the guitar-to-MIDI module on real recordings; the user names the folder | `library/midi/test/recordings.py` |
| Guitar-TECHS, H. Pedroza Villalobos, T. Taheri, W. Abreu, R. Corey, I. R. Roman (ICASSP 2025), https://zenodo.org/records/14963133 | CC BY 4.0 | The same on an electric guitar (its direct input and MIDI files); the user names the folder | `library/midi/test/electric.py` |

## Rust dependencies (fuzz/Cargo.lock)

| crate | version | licence | source |
|---|---|---|---|
| `arbitrary` | 1.5.0 | MIT OR Apache-2.0 | https://github.com/rust-fuzz/arbitrary/ |
| `cc` | 1.12.0 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | https://github.com/rust-lang/cfg-if |
| `find-msvc-tools` | 0.1.16 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs |
| `getrandom` | 0.4.3 | MIT OR Apache-2.0 | https://github.com/rust-random/getrandom |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | https://github.com/dtolnay/itoa |
| `jobserver` | 0.1.35 | MIT OR Apache-2.0 | https://github.com/rust-lang/jobserver-rs |
| `libc` | 0.2.191 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc |
| `libfuzzer-sys` | 0.4.13 | (MIT OR Apache-2.0) AND NCSA | https://github.com/rust-fuzz/libfuzzer |
| `memchr` | 2.8.3 | Unlicense OR MIT | https://github.com/BurntSushi/memchr |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | https://github.com/dtolnay/proc-macro2 |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | https://github.com/dtolnay/quote |
| `r-efi` | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | https://github.com/r-efi/r-efi |
| `serde` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| `shlex` | 2.0.1 | MIT OR Apache-2.0 | https://github.com/comex/rust-shlex |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/dtolnay/unicode-ident |
| `zmij` | 1.0.23 | MIT | https://github.com/dtolnay/zmij |
