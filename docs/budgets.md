# DSP budgets (ADSP-21469, 48 kHz)

Measured by `sound-bench` (crate `crates/sound-bench`): every kernel from `sound-dsp` is
assembled, linked and run in the `sharc` simulator of open-helixlt-sim (cycle counts follow
the stall rules of the SHARC Processor Programming Reference, PGR 4-109..4-120, as that
simulator models them), and its output is compared with the `sound-ref` reference. Unless a
row says "computed" or "formula", the cycle count is the simulator's.

Reproduce: `cargo run --release -p sound-bench -- nam | lstm | conv [--block N] [--json]`.

Assumptions:

* CCLK = 450 MHz, PCLK = 225 MHz: CLKIN 25 MHz, PLL multiplier 18, divider 2 (PMCTL). That is
  the data sheet maximum for the ADSP-21469 (ADSP-21467/21469 data sheet rev B), and it is
  what the maker's DSP start-up code programs (seen in the maker's firmware, run in the simulator;
  not verified on a unit, and others cannot repeat it). One DSP at 48 kHz has 9375 cycles per sample.
* % DSP = cycles per sample x 48000 / 450e6. "x" = instances that fit if nothing else ran.
* Memory in 32-bit words of internal RAM. Data space available to sound code: block 1 48K,
  block 2 32K (PM data: weights, IR spectra), block 3 30K (with a 2K stack). Total about 110K.
  Block 0 holds code.
* Test content is generated: randomly initialised NAM models in the trainer's preset
  shapes, random LSTMs, random decaying IRs. Cost does not depend on the weight values.
* External DDR2: kernels use internal memory unless a row says DDR2. Core accesses to DDR2 are
  timed by the simulator: port arbitration plus DDR2 row hit/miss, refresh and CAS
  (sharc `ext_wait` with adsp2146x `ext_core_time`, `Ddr2X16`). The bench programs the PLL to
  450 MHz and powers up the DDR2 controller as the maker's start-up code does. EP DMA is timed
  with the same DDR2 model: per-bank open rows, tRCD / tRP on a row change, refresh, and
  one DDR2 clock per word (as open-helixlt-sim models it, open question 57). The
  DDR2 and EP DMA figures below were measured that way and are final.

## Summary: what fits

| block | size | B=16 | B=32 | B=64 | B=128 | memory (words) | per DSP (B=32) | verdict |
|---|---|---|---|---|---|---|---|---|
| NAM WaveNet standard | 13.8K weights, 2x10 layers, 16/8 ch | 173.1% | 172.3% | 172.0% | no fit (memory) | 68K-84K | 0 | does not fit; MAC floor 71%; needs a whole DSP even optimised |
| NAM WaveNet lite | 6.6K, 12/6 ch, 7+13 layers | 86.7% | 85.8% | 85.4% | 85.2% | 36K-62K | 1 | fits, alone on a DSP |
| NAM WaveNet feather | 3.0K, 8/4 ch | 39.5% | 38.6% | 38.1% | 37.9% | 23K-40K | 2 | fits |
| NAM WaveNet nano | 0.8K, 4/2 ch | 12.7% | 11.9% | 11.5% | 11.3% | 11K-20K | 8 | fits easily |
| LSTM 1x8 | H=8 | 8.1% | 8.0% | 8.0% | 8.0% | <1K | 12 | fits easily |
| LSTM 1x12 | | 12.5% | 12.5% | 12.5% | 12.5% | 1K | 7 | |
| LSTM 1x16 | | 17.7% | 17.7% | 17.6% | 17.6% | 1.4K | 5 | |
| LSTM 1x20 | | 23.5% | 23.5% | 23.5% | 23.5% | 2K | 4 | |
| LSTM 1x24 | | 30.1% | 30.0% | 30.0% | 30.0% | 2.8K | 3 | |
| LSTM 1x32 | | 45.2% | 45.1% | 45.1% | 45.1% | 4.7K | 2 | |
| LSTM 1x40 | | 63.0% | 63.0% | 63.0% | 63.0% | 7.2K | 1 | |
| LSTM 2x16 | | 40.1% | 40.1% | 40.1% | 40.1% | 3.5K | 2 | |
| GRU 1x8 | H=8, AIDA-X layout | | 6.0% | | | 0.4K | 16 | |
| GRU 1x12 | | | 9.2% | | | 0.7K | 10 | |
| GRU 1x16 | | | 12.9% | | | 1.1K | 7 | |
| GRU 1x24 | | | 21.8% | | | 2.2K | 4 | |
| GRU 1x32 | | | 32.8% | | | 3.6K | 3 | |
| GRU 1x40 | | | 45.8% | | | 5.5K | 2 | about 73% of the LSTM of the same size |
| IR 1024 taps, UPOLS | 1024 | 2.6% | 1.7% | 1.3% | 1.1% | 4.8K-6K | 60 | the cab block of choice |
| IR 2048 taps, UPOLS | 2048 | 4.1% | 2.4% | 1.6% | 1.3% | 9.2K-10K | 41 | |
| IR 4096 taps, best of UPOLS/NUPOLS | 4096 | 3.0% | 2.5% | 2.3% | 1.6% | 18K | 26+ | |
| IR 8192 taps, best of UPOLS/NUPOLS | 8192 | 3.4% | 2.9% | 2.5% | 2.3% | 35K | memory-bound | memory, not cycles, limits it |
| IR 1024, direct FIR on the core | | 7.0% | 6.3% | 5.9% | 5.7% | 2K | 15 | only for short IRs (<= 128 taps) or zero latency |
| IR 1024, FIR accelerator, HWR formula | | 11.0% | 8.3% | 6.9% | 6.2% of the accelerator | 2K | 12 per accelerator | formula; runs beside the core |
| IR 1024, FIR accelerator, simulated | | | 13.7% (core waits) | | | 3K | | adsp2146x model, libsharc-rt polling driver; the per-call state copies of the C driver dominate the gap to the formula |
| WaveNet gated nano / feather / lite / standard | | | 26.6 / 79.6 / 157 / 310% | | | 13K-84K | | gated layers double the conv rows and add a gating pass |

WaveNet rows: measured 2026-11-28 with the 14-instruction WaveNet tanh (docs/nam-models.md).
The same simulator gave, with the earlier 20-instruction tanh, B=32: nano 13.3%, feather
41.5%, lite 90.2%, standard 178.8%. The earlier rows of this table (58% lite, 32% feather) were
measured with earlier simulator and kernel versions.

Rows within a block size are steady-state cycles per block divided by the block size. The
first block is excluded because it includes cold-start effects. Relative error vs the
reference: WaveNet <= 7e-7, LSTM <= 2e-7, convolution <= 2e-6.

## Recommendation: model sizes the firmware should support

1. **WaveNet: nano, feather and lite; not standard.** Standard needs 172% of one DSP at
   any block size. Its multiply-accumulate floor alone (13.3K MAC per sample at 2 MAC per cycle) is
   71%, so even a perfectly scheduled kernel leaves no room for the rest of a signal chain.
   Lite (86%) needs a DSP of its own. Feather (39%)
   and nano (12%) leave room, so two amps per DSP are possible. With two DSPs, a
   "standard" model is only feasible with one DSP dedicated to it and further optimisation
   (below). Even then it is better offered as "convert to lite" in soundconv.
2. **LSTM: hidden size up to 24 by default (<= 30%), up to 40 allowed (63%) as a
   one-amp-per-DSP option**, any number of layers within that budget (2x16 = 40%). GRU
   (measured) costs about 3/4 of the LSTM of the same size: GRU up to 32 (33%) is the
   same class as LSTM 24.
3. **Cab IRs: UPOLS with partition = block size for up to 2048 taps (<= 2.4% at B=32).** For
   longer IRs use non-uniform partitioning (4096-8192 taps for 2.5-3.4%). The 1024-sample
   IRs of the stock format (origin of this length not recorded) cost 1.7% at B=32, so 10+ cab slots are possible on
   cycles. Memory (about 4.6 words per tap) is the real limit: a 2048-tap IR takes 9K words.
4. **Block size: 32** is a good balance. WaveNet and LSTM costs are nearly independent of B,
   while convolution and per-call overheads favour larger B. B=16 costs +0.6% for WaveNet and
   about +1% per cab IR. B=128 does not fit standard WaveNet in internal memory.

## Voice banks (measured, B=32, stereo out)

Two voices per SIMD instruction where the voices read the same addresses (VA, FM), one
voice at a time where they read different table addresses (wavetable, sampler). All four
are bit-exact or within 2e-7 of `sound_ref::synth` / `sound_ref::fx::Sampler`. Interface
`<name>_bank(state *s, const void *events, float *out_l, float *out_r, int n)`; the firmware
writes per-voice fields (pitch increment, gate, velocity, pan) between blocks.

| bank | voices | cycles/sample | % DSP | per voice | notes |
|---|---|---|---|---|---|
| VA (PolyBLEP saw + pulse, SVF LP with filter envelope, amp + filter ADSR) | 16 | 1202 | 12.8% | 0.80% | filter coefficients at control rate (once per block) |
| FM, 4 operators, 8 algorithms, op4 feedback, velocity | 16 | 1481 | 15.8% | 0.99% | envelopes at control rate with a linear ramp per block |
| FM, 6 operators, 8 algorithms (ours), op6 feedback | 12 | 1821 | 19.4% | 1.62% | generic N-operator generator, mixed algorithms; 16 voices = 25.9% |
| FM, 6 operators, one algorithm per bank (a patch) | 16 | 1851-1979 | 19.7-21.1% | 1.23-1.32% | `fmn_bank_asm_for(6, Some(alg))`: only the nonzero terms, phases in registers; bit-exact with the general kernel |
| wavetable (2048-sample frames, frame and sample interpolation) | 12 | 426 | 4.5% | 0.38% | tables in internal memory (4 frames here); large table sets need DDR2 |
| sample player (16-bit, linear interpolation, loop / one-shot) | 16 | 431 | 4.6% | 0.29% | data in internal memory; DDR2 with EP DMA windows: 6.1%, overlapped 5.1% (see DDR2). The loop wrap's CALL comes before the last three instructions of the sample loop (PGR 4-74), tested over many loop passes (tests/sampler_loops.rs) |

The firmware's goal of 16 VA or 16 FM or 12 wavetable voices under 25% of a DSP is met.

## Effect and instrument blocks (measured, B=32)

All blocks use `void <name>_process(state *s, const float *in, float *out, int n)`
(`sound_dsp::blocks`, `asm/blocks/*.s`; plate generated by `sound_dsp::plate`). The cost
barely depends on B (per-call overhead ~90 cycles). Except the FDN, kick, snare and hat
(rel. error <= 2e-7), every block is bit-exact against sound-ref.

| block | cycles/sample | % DSP | state (words) | notes |
|---|---|---|---|---|
| biquad, 1 section | 13.9 | 0.15% | 12 | 8 cycles per extra section |
| biquad cascade, 4 sections (EQ) | 37.9 | 0.40% | 32 | |
| biquad cascade, 10 sections | 85.9 | 0.92% | 74 | |
| state-variable filter (Simper) | 21.9 | 0.23% | 8 | |
| chorus (modulated delay, 2K buffer) | 35.1 | 0.37% | 2.1K | |
| flanger (with feedback) | 35.1 | 0.37% | 0.5K | |
| phaser, 6 allpass stages | 50.1 | 0.53% | 24 | 5 cycles per extra stage |
| FDN reverb, 8 lines (21-66 ms) | 95.8 | 1.02% | 16K | memory is the limit (block 1/3) |
| plate reverb (Dattorro) | 161.8 | 1.73% | 36K | generated; all lines in one rotating ring buffer (was 254 with per-line set-up) |
| noise gate | 20.0 | 0.21% | 8 | |
| compressor (log domain) | 50.8 | 0.54% | 24 | |
| oscillator, saw (PolyBLEP) | 27.4 | 0.29% | 4 | |
| oscillator, square (PolyBLEP) | 47.4 | 0.51% | 4 | |
| ADSR envelope | 24.1 | 0.26% | 8 | |
| kick voice | 38.1 | 0.41% | 10 | |
| snare voice | 64.8 | 0.69% | 18 | |
| hi-hat voice | 38.8 | 0.41% | 12 | |
| tom (kick kernel, tuned) | 38.1 | 0.41% | 10 | |
| percussion (snare kernel: two inharmonic modes) | 64.8 | 0.69% | 18 | |
| clap (band-passed noise, burst retriggers, tail) | 45.0 | 0.48% | 12 | |
| octaver (sub-octave flip-flop) | 23.0 | 0.25% | 8 | |
| envelope filter (auto-wah, per-sample SVF coefficients) | 46.8 | 0.50% | 10 | |

A typical chain at B=32 is gate + compressor + WaveNet lite + 2048-tap cab + 4-band EQ +
chorus + delay + plate. It costs 0.2 + 0.5 + 58.1 + 2.4 + 0.4 + 0.4 + 0.4 + 2.7 = 65% of one DSP.
A drum machine with 16 voices (kick/snare/hat mix) costs about 7-11%.

Several instances of a generated kernel (two amp models, several cab IRs) link into one
image through `sound_dsp::asm::instance` (renames the kernel's symbols; tested with two
LSTMs in `tests/lstm.rs`).

## Ported open-source blocks (measured, B=32)

Ports from GPL-3-compatible projects (docs/third-party.md). The references follow the original
operation order, and the SHARC kernels follow the references.

| block | source | cycles/sample | % DSP | match | notes |
|---|---|---|---|---|---|
| Ladder filter, Huovilainen model, 2x oversampled | Surge sst-filters `VintageLadders.h` (GPL-3.0+) | 459 | 4.9% | 2.6e-7 | ten Padé tanh divisions per sample. Too expensive for a 16-voice VA bank (about 2.5x the voice); fine for mono/bass synth and 2-4 voices. The SVF stays the bank default. |
| tweed-style tone stack (3rd-order IIR, knob-dependent coefficients) | Guitarix `tonestack.dsp` (GPL-2.0+) | 21 | 0.22% | bit-exact | coefficients in f64 on the host at knob changes; component sets for a high-gain and a clean style included |
| 12AX7 preamp stage (Koren table, cathode feedback) | Guitarix `tube_transfer.py`, `tubestageF` (GPL-2.0+) | 70 | 0.75% | bit-exact | table generator ported and checked against Guitarix's published table |

A light algorithmic amp (2 tube stages, tone stack, power-amp stage, cab IR) would cost about
0.75 × 3 + 0.22 + 1.7 ≈ 4% of a DSP, against 12-86% for the neural models.

## Firmware engine blocks on SHARC kernels

Kernels that run the engine's own C state structs (open-helixlt-firmware `oct_st`, `ef_st`), so
that the firmware can replace its C loops directly:

| block | cycles/sample | % DSP | match vs the C semantics (sound_ref::fw) |
|---|---|---|---|
| octaver (Schmitt trigger, /2 and /4 flip-flops, octave up, tone filters) | 91.7 | 0.98% | bit-exact |
| envelope filter (8-sample redesign with dm_exp2 and dm_tan) | 69.3 | 0.74% | <= 6e-7 (divisions) |

## Firmware drum kernels (measured, n = 32)

Drop-in, bit-exact replacements for every kernel of the drum file that open-helixlt-firmware had
before its sounds became modules (`crates/sound-bench/tests/data/drm_kern_reference.s`)
except dk_zero (`sound_dsp::drm::drm_fast_asm("dk")`: same names, argument blocks and
operation order). They
are software pipelined, use multifunctions and parallel moves, and save only the registers
they use. `tests/drm.rs` compares them bit for bit with the firmware file on random
arguments, for n = 0..64 and in place.

| kernel | firmware (cycles/call) | fast | loop (instructions/sample) |
|---|---|---|---|
| dk_bq (biquad) | 410 | 219 | 11 -> 5 |
| dk_envmix | 273 | 179 | 6 -> 3 |
| dk_pan | 337 | 187-217 | 8 -> 3 |
| dk_squares, 6 oscillators | 1862 | 1348 | 9 -> 6 per oscillator |
| dk_noise | 531 | 407 | 13 -> 9 |
| dk_osc | 700 | 543 | 19 -> 13 (lower bound 12) |

The kit's worst case is every voice sounding at once (kick, snare, hat, 2 toms, clap, perc,
following drums.c render()). It costs 468 cycles/sample (5.0% of one DSP) with the firmware
kernels and 331 (3.5%) with the fast ones. In dk_osc, each iteration shapes sample k while it
advances the phase to k + 1. The fold `u > 1 ? 2 - u : u` becomes MIN(u, 2 - u), which is
equal for every u. Only the wrap's COMP / IF and three multiplies stay unpaired.

## Light amp reference patch (measured end to end, B=32)

`sound_ref::patch::LightAmp`, `sound-bench patch`. One image with every kernel of the chain,
called in place on one buffer per block, compared with the reference chain (3.3e-5).

| stage | cycles/sample |
|---|---|
| noise gate | 20.4 |
| 12AX7 preamp stage, gain 4 | 67.4 |
| 12AX7 preamp stage, gain 1 | 67.4 |
| tweed-style tone stack (3rd-order IIR) | 18.4 |
| power stage (12AX7 stage, gain 0.6) | 67.4 |
| cab, 1024 taps (UPOLS) | 156.7 |
| EQ, 3 peaking bands | 30.4 |
| chorus | 35.6 |
| plate reverb (wet 0.25) | 162.5 |
| **total** | **626 = 6.7% of one DSP** |

Without chorus and plate it is about 4%, so it fits next to a neural amp on the same DSP.
The cab IR is generated (`patch::cab_ir`).

### Cab IR loaded at run time

`conv::instance_runtime(m, max_taps, B)` reserves a context, and `_cv_load(ctx, taps, n)`
builds the partition spectra on the DSP from plain float32 taps. Each partition goes
through the convolver's own pack, FFT and split, so the spectra match the host-built ones to
rounding (tests/conv.rs `ir_loaded_at_run_time`). The cost is about 50,000 cycles (0.11 ms)
for 1024 taps at B=32. It always fills the whole reserved room, which clears a longer old
IR. To switch IRs without a glitch, load into a second context and swap the pointer at a
block boundary.

### NAM / LSTM / GRU weights loaded at run time

`sound_dsp::wload` (CLI `sound-bench wload ARCH c|asm`). The firmware gets the weights as a
resource in the trainer's flat order: the .nam `weights` list, or for GRU the Keras/AIDA-X
tensors (`Gru::from_weights`). It links the shared kernel (`wavenet::generate_shared`,
`lstm::generate_shared`, `gru::generate_shared`) plus `_wl_load` and `_wl_reloc`. Per
architecture, a generated C file carries:

- a relocatable instance image: per-bank arenas with their initial words, the pointer
  words to relocate, and the context and region-table offsets;
- the load map.

At run time the firmware places the arenas in its block state, applies `_wl_reloc` (bank
bases, plus the shared code's `wn_out*` symbols), then calls
`_wl_load(map, regions, weights, head_scale_index)`. The map is derived per architecture
by probing the instance builders, and checked against them on random weights. The loaded
instance runs bit for bit like a host-built one (tests/wload.rs), shared-code-only image
included.

| model | weights | map words | load (weights and map in DDR2) |
|---|---|---|---|
| WaveNet nano / nano gated | 842 / 1442 | 2921 / 5211 | 43K / 77K cycles (0.09 / 0.17 ms) |
| WaveNet feather / feather gated | 3026 / 5210 | 6081 / 10401 | 112K / 200K cycles (0.25 / 0.44 ms) |
| WaveNet lite / standard | 6554 / 13802 | 9111 / 13461 | not timed (more than feather) |
| LSTM 1x16 / 2x12 | 1201 / 1933 | 991 / 1501 | 19K / 30K cycles |
| GRU 8 / 16 | 273 / 929 | 491 / 971 | 10K / 31K cycles |

The relocations cost about 3,400 cycles (145 words for WaveNet). Swapping models without
a glitch takes a second instance: load it, then switch the context pointer at a block
boundary.

### Light amp as an engine block

`crates/sound-dsp/c/lightamp.{h,c}` holds the amp section of the light amp: gate, two 12AX7
stages, tone stack, power stage. The cab, EQ and effects are the engine's own blocks.
Parameters, in order: gate dB, pre 1, pre 2, model (0 tweed-style, 1 high-gain style, 2 clean-style), bass, mid,
treble, power. `la_data.c` (`sound-bench lightamp c`) holds the 12AX7 table, the kernel
state images at 48 kHz and the presets of `sound_ref::patch::presets`:

| preset | model | pre 1 / pre 2 / power | bass / mid / treble | rest of the chain |
|---|---|---|---|---|
| Light Clean | clean-style | 1.5 / 0.7 / 0.5 | 0.45 / 0.6 / 0.6 | cab 1024; EQ +2 dB 120 Hz, -1 dB 800 Hz, +2 dB 3.2 kHz; chorus; plate 0.3 |
| Light Crunch | tweed-style | 4 / 1 / 0.6 | 0.55 / 0.5 / 0.65 | the reference patch |
| Light Lead | high-gain style | 8 / 3 / 0.8 | 0.6 / 0.4 / 0.7 | cab 1024; EQ +1 / -3 / +2 dB; plate 0.25 |

On the DSP (tests/lightamp.rs, feature `cc`) the block runs bit for bit like
`LightAmpSection` for every preset, at **242 cycles/sample (2.6%)**. `la_set` designs the
tone stack in binary64 (sharc-cc `-fdouble64`, bit-exact with `Tonestack::design64_l` over
225 knob settings). It takes up to 95,000 cycles. Run it outside the audio interrupt (the
engine's background loop) and swap the 7 coefficient words in between blocks. Calling it
from the block itself on every knob movement would cost several blocks of DSP time.

### Self-trained NAM model rendered from a run-time image

`crates/sound-bench/models/light-amp-nano.nam` was trained by us (`sound-bench train-nam`,
`sound_ref::train`: exact gradient, Adam, 800 steps). It is a nano WaveNet modelling the
light amp's amp and cab, from a generated pluck sequence, with held-out ESR 0.044.
tests/nam_render.rs renders it the way the firmware does: shared WaveNet code, the
relocatable image placed in memory, `_wl_reloc`, then `_wl_load` from the .nam weights. The
output is within 7e-7 of the reference inference, with ESR 0.0085 against the light amp on
a held-out sequence.

| history placement | arenas, banks 1 / 2 (words) | cost |
|---|---|---|
| all in block 1 | 10,822 / 852 | 1115 cycles/sample (11.90%) |
| block 1 up to 4 K, then block 2 (fits the firmware's free 7 K / 15 K) | 4,422 / 7,252 | 1156 (12.34%) |

Histories in block 2 share the block with the weights (DM/PM conflicts, +3.3%). DDR2 is not
possible for histories: the dilated convolution reads them with SIMD dual moves, which
external memory does not support. History memory is about (k - 1) · Σ dilations · channels.
Nano needs about 10.6K words, feather about 21K at B=32. So feather needs more free internal
memory than the 24K the firmware has spread over three blocks, or a smaller model.

### Training material

`sound_ref::di` generates the DI performances the factory NAM models are trained on: 60 s per
instrument, with six sections (single notes over the range, chords, palm mutes, slides,
picked dynamics, finger dynamics) over several pickup tones. `sound_ref::train::
train_wavenet_batched` trains on random 8192-sample segments, each preceded by the receptive
field. This is exact, and 16 segments per step run on 3 threads. 1500 steps of a nano model took
about 2.7 hours of wall time on a busy computer. On the
DI held-out set, the new nano models reach 0.026 (light amp) and 0.037 (bass amp), against
0.21 and 0.20 for the earlier pluck-trained ones. Both results are recorded in
`crates/sound-bench/models/README.md`.

Our two guitar reference amps beside the light amp (`sound_ref::patch`):
- **`CleanAmp`:** high headroom. One 12AX7 at low gain, the clean-style stack, a light power
  stage and the 2x12 open cab. Between a 0.05 and a 0.5 sine it compresses by less than
  4.4 dB, where linear would be 20 dB.
- **`HighGainAmp`:** a gate, a 120 Hz tight high-pass, three 12AX7 stages with 100 Hz
  coupling high-passes, the modern high-gain stack, a driven power stage and the 4x12
  closed cab. Its 82 Hz response relative to 400 Hz is under half the clean amp's.

Both have nano models (`clean-amp-nano`, `high-gain-amp-nano`).

### Factory patches (rendered through the firmware)

`soundconv content` writes 11 factory patches as OHPR (formats §11) into factory.ohp:
- guitar: clean, crunch, lead and ambient;
- bass: clean and driven;
- synth: pad, lead and bass;
- a drum groove;
- guitar over a pad.

They use the factory models, cab IRs, the acoustic kit and the synth preset banks. NAM block
levels are calibrated from each model (`patches::nam_level`: the model's output on 4 s of
generated DI at RMS 0.05), so retraining a model keeps the patch levels.

A test of open-helixlt-firmware took each patch through the whole firmware path. It went when the sounds
became modules, so the figures below are those of the firmware before that, and no test repeats them:
1. the host's preset reader;
2. `App::apply_preset` with the pack as library, models and IRs as resources, kits and block
   presets as parameter writes;
3. the host's graph compiler;
4. the engine image in the simulated SHARC with the board's DDR2 arenas, DSP 1, then DSP 2 on
   DSP 1's link output.

Each patch plays 3 s of DI, chords or the sequencer.

| patch | plays | DSP 1 load | DSP 2 load | peak | RMS |
|---|---|---|---|---|---|
| Clean Shimmer (gate, comp, clean NAM, chorus, delay, room) | guitar DI | 17.8 % | 17.5 % | 0.61 | 0.082 |
| Crunch Rhythm (gate, drive, light NAM, room) | guitar DI | 19.1 % | 12.3 % | 0.60 | 0.106 |
| High-Gain Lead (gate, drive, high-gain NAM, tape delay, hall) | guitar DI | 19.1 % | 14.2 % | 0.46 | 0.103 |
| Ambient Wash (volume, clean NAM, chorus, tape delay, hall) | guitar DI | 15.6 % | 17.5 % | 0.58 | 0.078 |
| Bass Clean (comp, bass NAM, EQ) | bass DI | 16.7 % | 5.4 % | 0.25 | 0.059 |
| Bass Driven (comp, drive, bass amp, 1x15 cab) | bass DI | 8.5 % | 7.3 % | 0.44 | 0.100 |
| Warm Pad (wavetable, chorus, hall) | 4-note chord | 1.4 % | 21.3 % | 0.82 | 0.219 |
| Sweep Lead (wavetable, ping-pong delay, room) | 4-note chord | 1.4 % | 16.6 % | 0.21 | 0.092 |
| FM Bass (6-op FM) | 4-note chord | 1.4 % | 11.2 % | 0.27 | 0.061 |
| Drum Groove (acoustic kit, groove + fill) | sequencer, 96 BPM | 1.4 % | 7.1 % | 0.76 | 0.158 |
| Guitar Over Pad (clean NAM chain + wavetable pad an octave down) | DI + chord | 16.4 % | 29.2 % | 0.81 | 0.133 |

Our NAM models are amp-and-cab models (their reference amps end in a cab IR), so the patches
put no cab block after them. A second cab doubled the colour and clipped by up to 5 dB.

Limits checked: peak below 1.0 (no clipping), output live, each DSP at most 90 % of a
32-sample block at 450 MHz.

### Cab IRs (factory content, generated)

`sound_ref::cabs` generates the factory cabinet IRs: decaying noise plus a few early
reflections, through each cabinet's filters. The filters are the box's low cut, the
speaker's resonance and break-up region, and its high-frequency roll-off. None of them is
a capture, and all names are generic.

| id | name | low cut | main resonances / dips | roll-off |
|---|---|---|---|---|
| cab-1x12-open | 1x12 open-back | 80 Hz | +2 dB 120 Hz, +3 dB 2.4 kHz, -3 dB 4 kHz | 5.2 / 6.5 kHz |
| cab-2x12-open | 2x12 open-back | 70 Hz | +2.5 dB 110 Hz, +2 dB 1.8 kHz, -4 dB 3.3 kHz | 4.8 / 6 kHz |
| cab-4x12-closed | 4x12 closed-back | 65 Hz | +4 dB 100 Hz, -2.5 dB 700 Hz, +3 dB 2.6 kHz | 4.4 / 5.4 kHz |
| cab-1x10-small | 1x10 small combo | 120 Hz | +2 dB 200 Hz, +2.5 dB 1.5 kHz, -3 dB 5 kHz | 5.8 / 7 kHz |
| cab-4x10-bass | 4x10 bass cab | 45 Hz | +4 dB 90 Hz, -2.5 dB 1 kHz | 3.2 / 4.2 kHz |
| cab-1x15-bass | 1x15 bass cab | 38 Hz | +5 dB 70 Hz, -2 dB 400 Hz, +1.5 dB 1.6 kHz | 2.4 / 3.3 kHz |

`soundconv content -o DIR` writes them as IR containers, 1024 taps each, which a 1024-tap
UPOLS runs at 1.7% at B=32. The light amp's cab and the self-trained models come out as
model containers, all packed into `factory.ohp`. Everything goes through the same
conversion path as user content, with licence GPL-3.0-or-later. No rendered WAVs are
committed: the packs are built from the generators.

Third-party IRs and models go through `soundconv import`:

- only SPDX licences from a free, GPL-3.0-compatible list are accepted;
- an author and a source URL are required, and the source file's sha256 is recorded;
- free-text terms, LicenseRef, exceptions and personal use are refused;
- `--bundle FILE` appends the attribution row to the attribution file of the user's own
  pack, and only for CC0 or CC-BY content. Nothing third-party is committed to this
  repository (ADR-SND-NO-BUNDLED-CONTENT).

### Drum kits (factory content, synthesised)

`sound_ref::fwdrums` mirrors the engine's `drums` block: `trigger` and `render` of
drums.c, the drm_kern.c kernels in C order and `bq_design`. It is
checked bit for bit against the firmware's own host build: `tests/fw_drums.rs` compiles the
pinned engine sources with the system C compiler and compares every voice, for the default
settings and both kits. That check also caught a one-ulp error in the fw.rs mirror's π/2
constant (`dm_sin` / `dm_cos`), now fixed. The
factory kits are `drums` presets, and each voice of a kit is rendered to a one-shot exactly
as the block plays a full-velocity hit. The `perc` voice gives two one-shots, rim and bell.
`soundconv content` writes each kit as an `.ohk` container (formats §8) with its 35-value
block preset:

| id | name | character |
|---|---|---|
| kit-acoustic | Acoustic-style kit | lower tunings, longer toms, quiet clap, rim click |
| kit-electronic | Electronic kit | long low kick (tune -6, decay 3), short bright snare and hats, loud clap, bell |

### Wavetable sets and synth presets (factory content)

`sound_ref::wavetables` builds six 8-frame morph sets in the engine synth's layout (8 frames ×
6 mip levels × 256, stride 258), using the rules of the engine's own `syn_wt_build`:
min(127, 128 >> L) harmonics per level, each frame scaled from its level-0 peak, wrap
points. The sets are pulse-width sweep, vowel sweep, brightness sweep, odd to even, drawbar
organ and metallic. A test checks the band limit of every level by DFT. They ship as `.ohw`
(formats §9) and are loaded as a resource; the engine keeps its built-in set otherwise.

`sound_ref::synthpresets` holds the parameter tables of `synth_fm6` (44) and `synth_wt` (42),
pinned from blocks.toml of the firmware (still the leading parameters: synth_wt has
appended `table`, the .ohw resource id, left at its default). The presets are overrides of the defaults,
checked against the ranges:
- FM6: electric piano, bell, FM bass, brass, organ, pluck, using the algorithms of
  `synth::fm6_algorithm`. A test checks that each preset's carriers sound.
- Wavetable: warm pad, sweep lead, formant bass, glass keys.
They ship as `.ohb` preset banks (formats §10), which the host applies as one parameter
write.

`sound_ref::fxpresets` does the same for two effect blocks, with their tables from blocks.toml
as the blocks were added: the photocell vibe (`photovibe`, 60: chorus
vibe, vibrato, wide throb, pedal ramp, bass vibe) and the rotary speaker (`rotary`, 61: chorale
to tremolo, fast driven, wide slow brake). They ship as `presets-photovibe.ohb` and
`presets-rotary.ohb`. The shimmer reverb (`shimmer`, 62: cathedral, octave halo, fifths bloom)
and the harmonizer (`harmonizer`, 63: twin lead third, choir third and fifth, low fourth and
octave, all in E minor) followed as `presets-shimmer.ohb` and
`presets-harmonizer.ohb`.

## Non-uniform partitioned convolution, simulated

`sound_bench::budget::nupols_sim` runs a real NUPOLS in the simulator. Each partition size
has its own shared UPOLS code. A size-P segment collects P input samples, runs once every
P/B blocks, writes into a delay ring, and is added at its IR offset (vec_add/vec_copy helpers).
The firmware performs exactly this call sequence. Output vs direct FIR: <= 3e-7 relative.

| IR | B | scheme | mean % DSP (simulated) | computed | peak block, not spread |
|---|---|---|---|---|---|
| 2048 | 16 | 16x16 + 14x128 | 2.8% | 2.6% | 18.5% |
| 4096 | 16 | 16x16 + 30x128 | 3.2% | 3.0% | 22.9% |
| 8192 | 16 | 32x16 + 30x256 | 3.5% | 3.4% | 27.8% |

The mean matches the cost model within ~6% (call overheads). The peak shows that the large
segment's transform must run at a lower priority, or be split across its P/B blocks. The
firmware scheduler has to do that; a single-priority engine would see the peak.

## DDR2 (measured, B=32, core accesses timed)

The same kernels with their large data in DDR2 (`sound-bench ddr2`):

| block | internal | DDR2 | extra per access | notes |
|---|---|---|---|---|
| sampler bank, 16 voices | 4.6% | 7.5% | ~8.5 cycles | 2 sequential reads per voice and sample, mostly row hits |
| wavetable bank, 12 voices (4 frames internal / 64 frames DDR2, 131K words) | 4.6% | 20.9% | ~33 cycles | 4 scattered reads per voice and sample; row misses dominate |
| FDN hall, 8 lines x3 (64-200 ms, 48K words) | 1.0% (x1 internal) | 4.7% | ~22 cycles | 16 accesses per sample (8 reads, 8 writes) at 8 rows |

### EP DMA block streaming (measured, waited for; final)

The kernels are unchanged (or changed only in address bookkeeping). A driver moves the data
between DDR2 and internal buffers with one chained EP DMA (channel 0) per block. The driver
starts the chain and **polls it to completion**, so the figures include the whole transfer
time. A firmware driver that prefetches one block ahead and runs the transfer during other
blocks gets closer to the internal figures (next section). EP DMA words are timed by the
DDR2 model: open rows per internal bank, row activation, refresh. The figures were rerun on
the simulator with that model. They are final. Block bursts are sequential and stay
within a row almost all the time, so page timing changed them very little: sampler fetch
4,652 cycles per block against 5,059 with the old flat model, FDN unchanged. All variants
match the reference bit for bit.

| block | internal | DDR2 core reads | EP DMA streamed | of which DMA (cyc/blk) | method |
|---|---|---|---|---|---|
| FDN hall x1 (16K words) | 1.0% | - | 1.7% | ~2000 | per line, write the B-word buffer back, read the next block's oldest B samples (`blocks::fdn_streamed`, `epdma_lines`; line lengths rounded up to multiples of B) |
| FDN hall x3 (48K words) | - | 4.7% | 1.7% | ~2000 | the same; the cost does not depend on the line length |
| sampler bank, 16 voices | 4.6% | 7.5% | 6.1% | ~4650 | per voice a window of ceil(rate·B)+4 samples in two parts (up to the loop end, then from the loop start); `sampler_stream` rebases its address on a loop (`blocks::sampler_streamed`, `sampler_fetch`) |
| wavetable 12 voices, 64 frames, patch (all voices on one frame pair) | 4.5% | 20.9% | 5.2% mean, 6.5% worst | 2 frames per change | shared cache of 8 frame slots (16K words), direct-mapped, filled by EP DMA on a miss (`synth::wt_cached`, `wt_cache`); the frame steps every 8 blocks |
| the same, voices on 24 different frames | 4.5% | 20.9% | 10.5% mean, 19.7% worst | up to 16 frames | slots claimed by another frame in the same block fall back to DDR2 reads for that voice (always correct, slower) |

B=16 and B=64 are in `sound-bench ddr2`: the FDN takes 2.0% and 1.5%.

### Overlapped streaming (the transfer runs while the previous block is processed)

These drivers start the DMA chain for block k+1 before block k is processed and return
without waiting. The next call waits only if the chain hasn't finished. They match the
reference bit for bit, with the same DDR2 page timing (final).

| block | waited (above) | overlapped | driver per block | method |
|---|---|---|---|---|
| FDN hall x1 / x3, B=16 / 32 / 64 | 1.7% (B=32) | **1.3% / 1.16% / 1.1%** (internal 1.0%) | 393 cycles incl. wait | `fdn_streamed2`, `epdma_lines2`: two buffers per line; the chain writes block k-1 back and reads block k+1 into the same buffer (lines of at least 3B, multiples of B) |
| sampler bank, 16 voices, B=16 / 32 / 64 | 6.1% (B=32) | **5.8% / 5.1% / 4.8%** (internal 4.6%) | 1,268 cycles mean, 1,586 worst (a refetch) | `sampler_streamed2`, `sampler_fetch2`: two windows per voice. Block k+1's window starts at trunc(pos + rate·B) - 1 after the loop wrap and is prefetched during block k. At the next call it is checked against the actual position (3 samples of slack); a voice that misses (new note, a wrap decided by rounding) is fetched synchronously, so the output never depends on the prediction. The region words ceil(end)+1 and the loop start are precomputed per voice (`blocks::sampler_region`, rewritten with the voice's region). The parity picks the window slots through M-register offsets, so there are no branches, and idle voices are skipped. |
| wavetable cache, patch / spread | 5.20% / 10.50% mean | 5.48% / 10.74% mean (worst 8.3% / 21.5%) | | `wt_cache2`: a miss reads DDR2 for one block while its slot fills in the background. **Worse than waiting**: one block of DDR2 frame reads costs more than a two-frame DMA. Overlap would need frame changes to take effect one block late (worth at most about 0.7% mean), so the waited cache stays the recommendation. |

The sampler driver's bookkeeping is down to about 79 cycles per active voice (it was 120).
The rest is call entry/exit and the DMA register polling.

Conclusions:
- Long reverbs belong in DDR2 with block streaming. A hall of any length costs about the
  same as an internal one plus about 2000 cycles of DMA per block.
- The sampler gains less: each voice needs two DMA parts per block, so the descriptor work
  is about the size of the transfer. With overlap (below) it costs 5.1% at B=32.
- Wavetables should share a frame cache. A patch, where the voices share a table position,
  costs about the same as internal memory. Voices spread over many frames need more slots:
  each slot is 2049 words.

## State and instances

- Effect blocks and voice banks: state pointer, any number of instances.
- UPOLS: `conv::generate_shared(B)` + `conv::instance(ir)`. One code copy per block size
  serves any number of IRs of any length (`_cv_run(ctx, x, y)`).
- LSTM: `lstm::generate_shared(LstmArch::new(layers, H, skip), B)` + `lstm::instance(model)`
  (`_ls_run(ctx, x, y)`).
- WaveNet: `wavenet::generate(net)` plus `wavenet::instance(other_net)` (same architecture). The
  per-model data go through a `Sink` (assembly labels for the static instance, `Mem`
  allocation for the others), and `_wn_run(ctx, x, y)` serves any instance.
- GRU: `gru::generate_shared(H, skip, B)` plus `gru::instance(model)` (`_gru_run(ctx, x, y)`).
- Plate: `plate::generate_shared(p)` plus `plate::instance(p)` (`_plate_run(ctx, in, out, n)`). Two
  full-rate plates need 72K words, so a second one only fits if its lines go to DDR2.

## What needs optimisation (measured opportunities)

| item | now | target | how |
|---|---|---|---|
| WaveNet activation pass | 14 cycles per channel pair (13 without head accumulation; was 20) | ~12 | done: a 2/2 rational tanh with one Newton step (docs/nam-models.md): -10.8% on nano, -7% on feather. Left: storing the result and the head through the next iteration's free slots (software pipelining) |
| WaveNet conv/1x1 overhead | n+4 per pair (n MACs) | n+2 | alternate accumulators across pairs, fold the residual into the first MAC |
| WaveNet memory | histories (K-1) d + B frames per layer | same | inherent; standard at B=128 needs DDR2 or 16-bit histories |
| LSTM tanh passes | 50 H cycles per sample | ~28 H | same pipelining as WaveNet; gates of all four kinds share one pass already |
| FFT transforms (UPOLS) | ~88 cycles/sample at B=32 | ~45 | SIMD split/merge (now SISD), pipelined butterflies (10 instructions per two butterflies, the memory floor is 5). Not done: a cab costs 1.7-2.4% already. |
| code size | fully unrolled per model (LSTM 40: 3.7K instructions) | | hardware loops for long MAC chains; state-pointer variants so one image serves several instances |

## Method notes

* Every kernel the tests assemble goes through sharc-as's loop check (branches, calls and
  returns near a DO loop end, PGR 4-54..4-75). The bench's `build` fails on any loop-check
  warning, so CI enforces it for all of sounds' asm, including generated kernels and the
  pinned firmware reference. The simulator executes the loop end atomically and does not
  model these hazards, so tests alone would not catch them. The simulator's core now checks
  them at run time, and the bench runs with `Sharc::strict`: a loop hazard with undefined
  hardware behaviour (or an undefined opcode, or unbacked memory) halts the test.

* **WaveNet** (`sound_dsp::wavenet`): per layer three passes over the block (dilated
  convolution with bias and input mixin, tanh with head accumulation, residual 1x1). SIMD
  works on two output channels at once with broadcast inputs. The histories are circular
  buffers sized (K-1) d + B frames. Weights are in block 2 and histories in blocks 1/3, so every MAC
  instruction does one DM and one PM access without a bank conflict. The tanh is a (2,2)
  rational fit, clipped at |x| = 5, with RECIPS and one Newton step: max error 5.6e-5
  (`sound_ref::act::tanh_wn`, docs/nam-models.md). LSTM and GRU keep the (3,3) fit with
  max error 9.1e-7 (`sound_ref::act::tanh_dsp`, `tools/tanh_fit.py`): RECIPS plus two Newton
  steps.
* **RECIPS seed:** the hardware's seed table is unpublished (8-bit accuracy documented). The
  WaveNet tanh (one Newton step) is checked by crates/sound-ref/tests/tanh_seed.rs. The
  divisions with two Newton steps (envelope filter `fwenv`, VA bank filter design) are
  checked by tests/recips_seed.rs, which runs the references with seeds at ±2^-8 and with a
  random seed error. The division stays within 1.5e-7 relative, and the output within
  8.7e-7 of exact division, against a test tolerance of 1e-4, so no third step is needed.
* **LSTM** (`sound_dsp::lstm`): gate rows in SIMD pairs, sigmoid as tanh(x/2) with the 1/2
  folded into the weights (exact), so all gates go through one tanh pass. Per-sample work
  cannot be batched across the block.
* **UPOLS** (`sound_dsp::conv`): real 2B FFT via a B-point complex FFT. DIF forward, DIT
  inverse and the real split all work in bit-reversed order, so no reordering pass is
  needed. The MAC takes 2.000 cycles per bin and partition (measured).
* **NUPOLS**: computed from the measured UPOLS parts at each partition size (transform cycles
  per block, MAC cycles per bin). The search covers all size sets B 2^i (P <= 1024) with
  each size-P segment starting at offset >= 2P, so its transforms can be spread over P/B
  blocks. The spreading itself (splitting an FFT across blocks, or a lower-priority
  thread) is not implemented. Best schemes: e.g. 8192 taps at B=16: 32 x 16 + 30 x 256.
* **FIR accelerator (simulated)**: the adsp2146x peripheral model (FIR accelerator with
  exact arithmetic, DMA and HWR timing) sits on the core's bus. It is driven by
  libsharc-rt's `sharc_fir_accel_f` (C, compiled by sharc-cc) through
  `sound-dsp/c/cab_accel.c`. The measured cycles are the core waiting for the polling driver.
* **FIR accelerator (formula)**: HWR ch. 7 "FIR Throughput", (49 + 4N + W(N/4 + 2)) PCLK per channel
  and window for N <= 1024 taps, at PCLK = CCLK/2. Longer filters use ceil(N/1024) passes.
  The accelerator reloads coefficients and delay line for every TCB (the 4N term), so it is
  less efficient than the core's UPOLS. Its value is that it runs beside the core.
  FIR/IIR/FFT share one accelerator (PMCTL1 ACCSEL). These rows are the formula
  only; the simulated FIR accelerator has a row of its own.
* Per-call overhead (register save/restore, setup) is included in the per-block numbers.

## GPL-3-compatible open DSP code worth porting

Licences were checked against each project's repository (SPDX id or COPYING):

| project | licence | what is worth taking | SHARC cost / status |
|---|---|---|---|
| Guitarix | GPL-2.0-or-later (some files GPL-3/LGPL-3) | tube stage and tonestack models (Faust-generated), the Guitarix "gx" amp chain as an alternative to NAM | Faust-generated per-sample C. The tone stack, the 12AX7 table and the tube stage are ported and measured (above); the "gx" chain is not. |
| AIDA-X / RTNeural | GPL-3.0 (AIDA-X), BSD-3 (RTNeural) | LSTM/GRU model format and semantics | the LSTM and GRU generators above cover the inference. |
| Surge XT | GPL-3.0 | filter models (ladder, OB-Xd style, vintage ladder), wavetable/alias-suppressed oscillators | good candidates for the synth blocks. The ZDF filters are a few biquad-equivalents each (~10-20 cycles/sample in asm). The vintage ladder is ported and measured (above); the others are not. |
| Dragonfly Reverb | GPL-3.0 (engine from Freeverb3, GPL-2.0-or-later) | room/hall/plate algorithms | the measured FDN (1.0%) and Dattorro plate (2.7%) blocks show what such structures cost here. A direct port of the Freeverb3 code is mostly delay lines and allpasses, which suit the SHARC (circular buffers). Hall-size delay memory needs DDR2. |
| Freeverb (Jezar) | public domain | 8 combs + 4 allpasses per channel | ~40 cycles/sample stereo in asm, trivially portable |
| Faust libraries | per file: mostly MIT/STK-4.3, some LGPL | filters, effects, physical models | usable as algorithm sources. Generated C goes through sharc-cc. |

What has been ported from these projects is in "Ported open-source blocks" above and, with its authors, in
docs/third-party.md:

- from Surge (sst-filters, sst-basic-blocks): the Huovilainen ladder filter, with its fast tanh and exp;
- from Guitarix: the tone stack with its three sets of component values, the 12AX7 table and the tube stage.

Nothing of the other projects in the table is in the kernels. The blocks above already cover the structures of
their reverbs and filters at measured cost (FDN 1.0%, plate 1.7%, SVF 0.2%), so porting those would not beat
our own. What could still help is the rest of Surge XT's filter set (the ZDF models) for the VA bank, where we have
only the SVF. It would be ported to assembly in the pair-field style of the voice banks, with the original order of
operations kept as sound-ref ground truth.

## C compiler (sharc-cc) as an implementation path

The same biquad cascade compiled with sharc-cc ran at 58 cycles per sample and section with
an early state of open-sharc-toolchain, and now takes 27.9 (docs/perf.md "User kernels" there). The hand
assembly takes 8. The compiler's user benchmarks also cover WaveNet layer, LSTM gate, UPOLS
MAC and FIR shapes taken from these kernels. Every budget above comes from assembly. C is
an option for control code and for blocks that cost under ~0.5% anyway.
