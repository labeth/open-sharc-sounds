# Content formats (soundpack v1.0)

Normative description of the files the unit loads: neural models (`.ohm`), impulse responses
(`.ohi`) and packs (`.ohp`). The reference implementation is `crates/soundpack` (`no_std` +
`alloc`, usable in the host firmware); `crates/soundconv` writes these files from user content.

Conventions: all integers and floats are little-endian; `f32` is IEEE 754 binary32. Every
field is 4 bytes or a multiple of 4 and 4-byte aligned, because the SHARC addresses memory in
32-bit words and the host copies chunks to it unchanged. A **string** is `u32 length`, the
UTF-8 bytes, then zero padding to a multiple of 4. A **bool** is a `u32` that is 0 or 1; any
other value is an error. "Reserved" fields are written as 0 and ignored by readers.

## 1. Design rules

- One container layout for all kinds (§2), with a CRC-32 per chunk and over the header and
  directory, and a SHA-256 per pack item (§6). A reader verifies all of them before using
  any field, and never trusts a length or count without a bound.
- Versioning: the container carries `major.minor`. A reader rejects an unknown major and
  accepts any minor; a minor version only adds chunks or appends fields at the end of a chunk,
  and readers ignore unknown chunk tags. The model weights layout has its own version (§4.1).
- Every item carries its licence and provenance (§3); content without a licence is accepted
  only as personal use, which marks it not for redistribution at every level.
- Models are stored in canonical NAM weight order (§4.3), so
  that there is one source of truth; any DSP-specific repacking (PEx/PEy channel pairs,
  padding) happens at load time in `sound-dsp` and is not part of the file format.

## 2. Container

```
offset size
0x00   4    magic         "OHSM" model | "OHSI" IR | "OHSP" pack
0x04   2    major         1
0x06   2    minor         0
0x08   4    chunk count   <= 4096
0x0C   4    total size    bytes from 0x00 to the end of the last chunk
0x10   4    flags         bit 0: not for redistribution; other bits 0
0x14   8    reserved
0x1C   4    header CRC    CRC-32 over bytes 0x00..0x1B, then the whole directory
0x20   16·n directory     n × { tag[4], offset u32, size u32, CRC-32 u32 }
            chunks        each at a 16-byte aligned offset, in directory order,
                          zero padding between them
```

- CRC-32 is the zlib/IEEE CRC (reflected polynomial `0xEDB88320`, init and final XOR
  `0xFFFFFFFF`; check value of `"123456789"` is `0xCBF43926`), the same CRC the host uses for
  its slot file system (helixLT spec 09 §3).
- Chunk placement: `offset % 16 == 0`, `offset >= 0x20 + 16·n`, each chunk starts at or after
  the end of the previous one, and ends at or before `total size`. The 16-byte alignment lets
  the DSP DMA weights straight into SIMD-aligned buffers.
- Input may be longer than `total size` (e.g. read in whole 512-byte sectors); the extra bytes
  are ignored. The only bytes no checksum covers are the zero padding between chunks.
- The flags bit 0 must agree with the item's licence record (§3) and, for packs, with the items
  (§6); a disagreement is an error.

## 3. Common chunks

### 3.1 `LICN` licence and provenance (required in models and IRs, optional in packs)

| field | type | meaning |
|---|---|---|
| flags | u32 | bit 0 redistributable, bit 1 personal use only; other bits must be 0 |
| spdx | string | SPDX licence expression (SPDX 2.3 annex D syntax), or empty |
| licence_text | string | free-text licence or terms as stated by the author, or empty |
| author | string | who made the capture/IR |
| source_url | string | where it was obtained |
| title | string | the work's title as its author names it |
| copyright | string | copyright notice to keep with the content |
| notes | string | anything else (e.g. "licence confirmed by e-mail") |

Acceptance rule (writers and the unit apply it identically):

1. `personal use` and `redistributable` must not both be set.
2. A non-empty `spdx` must be a syntactically valid expression (ids are not checked against the
   SPDX list, which changes; the converter only warns about ids it does not know).
3. If both `spdx` and `licence_text` are empty, the item is accepted only with `personal use`
   set.
4. Container flag bit 0 (not for redistribution) is set exactly when `redistributable` is clear.

The licence is the user's statement about the content they load; it is recorded as given.
`soundconv` refuses to write an item without a licence unless `--personal-use` is given, and
refuses to put a not-for-redistribution item into a pack unless the pack is itself built as
personal (§6).

### 3.2 `META` descriptive metadata (optional)

`count u32` (≤ 1024), then `count` pairs (key string, value string). Keys are non-empty,
lowercase ASCII letters, digits and `_`; unknown keys are kept and ignored. Defined keys:

| key | content |
|---|---|
| `name` | display name |
| `description` | free text |
| `gear_make`, `gear_model`, `gear_type`, `tone_type`, `modeled_by` | as in NAM metadata |
| `date` | ISO 8601 date-time of the original export |
| `tags` | comma-separated |
| `source_file` | original file name |
| `source_format` | `nam`, `rtneural`, `wav` |
| `source_version` | version string of the source format |
| `source_hash` | NAM `weights_hash` when present |
| `source_sha256` | SHA-256 (hex) of the original file |
| `sound_bench` | JSON result of `sound-bench model` (cycles per sample, % of one DSP, memory words) measured at conversion, when available |
| `converter` | e.g. `soundconv 0.1.0` |

## 4. Neural model, magic `OHSM`

Chunks: `MDHD` (required), `ARCH` (required), `TENS` (required), `DATA` (required), `LICN`
(required), `META` (optional). Order as listed is what writers emit; readers find chunks by tag.

### 4.1 `MDHD` header (64 bytes)

| off | field | type | meaning |
|---|---|---|---|
| 0x00 | architecture | u32 | 1 WaveNet, 2 LSTM, 3 GRU, 4 Linear |
| 0x04 | layout | u32 | weights layout version, 1 (§4.3) |
| 0x08 | sample rate | f32 | Hz the model was trained at (> 0, may be non-integer) |
| 0x0C | audio inputs | u32 | 1 |
| 0x10 | audio outputs | u32 | 1 |
| 0x14 | receptive field | u32 | input history in samples (§4.2); 0 for recurrent models |
| 0x18 | parameter count | u32 | total elements over all tensors |
| 0x1C | flags | u32 | bit 0 input skip: add the audio input to the output (AIDA-X `in_skip`) |
| 0x20 | input gain | f32 | dB applied to the input before the model (AIDA-X `in_gain`; 0 otherwise) |
| 0x24 | output gain | f32 | dB applied after the model (AIDA-X `out_gain`; 0 otherwise) |
| 0x28 | input level | f32 | dBu of digital full scale at the modelled gear's input (NAM `input_level_dbu`); NaN unknown |
| 0x2C | output level | f32 | dBu at the output (NAM `output_level_dbu`); NaN unknown |
| 0x30 | loudness | f32 | dB under NAM's standardised input (NAM `loudness`); NaN unknown. NAM suggests `−18 − loudness` dB as the level-matching gain |
| 0x34 | gain heuristic | f32 | 0..1, how much gain/compression (NAM `gain`); NaN unknown |
| 0x38 | source format | u32 | 0 native, 1 NAM, 2 RTNeural/AIDA-X (informational) |
| 0x3C | control inputs | u32 | inputs besides audio (conditioned RNNs: `input size − 1`) |

The reader checks the receptive field, control inputs and parameter count against the
architecture and tensors. A model whose sample rate is not 48 kHz is valid; running it needs a
resampler around the model (runtime's decision).

### 4.2 `ARCH` architecture descriptor

All fields u32 unless noted.

**WaveNet (1):** `n_arrays` (1..16), `head_scale` (f32, finite), then per layer array:
`input_size, condition_size, head_size, channels, kernel_size, activation, gated (bool),
head_bias (bool), n_layers (1..256), dilation[n_layers]`.
Rules: every size and dilation in 1..65536; `condition_size = 1` (the audio input conditions
every layer); the first array has `input_size = 1`; array `i > 0` has `input_size =
channels[i−1]` (layer outputs chain) and `channels = head_size[i−1]` (head outputs chain); the
last array has `head_size = 1`. Receptive field = Σ arrays Σ layers `dilation · (kernel_size − 1)`.

**LSTM (2):** `input_size, hidden_size, num_layers (1..16), output_size (= 1)`.

**GRU (3):** `input_size, hidden_size, output_size (= 1)`; one layer, "reset after" form.

**Linear (4):** `receptive_field` (taps), `bias` (bool). Receptive field in the header is
`taps − 1`.

Activation codes: 0 identity, 1 tanh, 2 hardtanh, 3 fasttanh, 4 relu, 5 leakyrelu (slope 0.01),
6 sigmoid, 7 silu, 8 hardswish, 9 softsign. The runtime implements 0–6 (tanh and fasttanh run as
the same approximation); `soundconv` refuses the others unless `--allow-unsupported`.

### 4.3 Tensors: `TENS` table and `DATA` blob

`TENS`: `count u32`, then `count` entries of 40 bytes:

| off | field | meaning |
|---|---|---|
| 0x00 | role | code below |
| 0x04 | a | layer array index (WaveNet), else 0 |
| 0x08 | l | layer index within the array / LSTM layer, else 0 |
| 0x0C | dtype | 0 f32, 1 Q15 per-row, 2 Q7 per-row |
| 0x10 | rows | outputs |
| 0x14 | cols | inputs |
| 0x18 | taps | kernel taps (1 for matrices and vectors) |
| 0x1C | offset | byte offset in `DATA`, multiple of 16 |
| 0x20 | size | bytes (must equal the dtype's size for the shape) |
| 0x24 | reserved | 0 |

The table must list exactly the tensors of the architecture, in this order, with these shapes
(`C` channels, `G = 2C` if gated else `C`, `K` kernel size, `H` hidden size):

| arch | per | role (code) | rows × cols × taps |
|---|---|---|---|
| WaveNet | array a | rechannel (1) | C × input_size × 1 |
| | layer l | conv weight (2) | G × C × K |
| | layer l | conv bias (3) | G × 1 × 1 |
| | layer l | input mixin (4) | G × condition_size × 1 |
| | layer l | 1×1 weight (5) | C × C × 1 |
| | layer l | 1×1 bias (6) | C × 1 × 1 |
| | array a | head rechannel (7) | head_size × C × 1 |
| | array a | head bias (8), only if head_bias | head_size × 1 × 1 |
| LSTM | layer l | W (16) | 4H × (in_l + H) × 1, `in_0 = input_size`, `in_l = H` |
| | layer l | b (17) | 4H × 1 × 1 |
| | layer l | initial h (18) | H × 1 × 1 |
| | layer l | initial c (19) | H × 1 × 1 |
| | model | dense W (32) | 1 × H × 1 |
| | model | dense b (33) | 1 × 1 × 1 |
| GRU | model | W (24) | 3H × input_size × 1 |
| | model | U (25) | 3H × H × 1 |
| | model | input bias (26) | 3H × 1 × 1 |
| | model | recurrent bias (27) | 3H × 1 × 1 |
| | model | dense W (32), dense b (33) | as LSTM |
| Linear | model | weights (40) | 1 × 1 × taps |
| | model | bias (41), only if bias | 1 × 1 × 1 |

**Layout 1** (element order inside a tensor): `[rows][cols][taps]`, row-major, rows = outputs.
This is the order of NAM's flattened `weights` array:

- Dilated convolution `[out][in][tap]`: tap 0 multiplies the oldest input `x[t − d·(K−1)]`,
  tap K−1 the newest `x[t]`. Linear models: tap 0 is the oldest of the `taps` inputs.
- WaveNet layer: `z = conv(x) + mixin · cond`; not gated: `z = act(z)`; gated: `z = act(z[0..C])
  ⊙ sigmoid(z[C..2C])`; head accumulator `+= z`; output `x + 1×1 · z`. Array: input rechannel,
  layers, head rechannel of the accumulated head input. Model output = `head_scale ·` last head.
- LSTM: `W` acts on `[x; h]` (input first), gate order i, f, g, o (PyTorch), one combined bias;
  `c = σ(f)·c + σ(i)·tanh(g)`, `h = σ(o)·tanh(c)`; initial states from roles 18/19 (zeros for
  RTNeural imports). Output `dense W · h + dense b`.
- GRU (Keras "reset after"): gate order z, r, c in `W`, `U` and both biases;
  `z = σ(W_z x + b_z + U_z h + b'_z)`, `r = σ(W_r x + b_r + U_r h + b'_r)`,
  `c = tanh(W_c x + b_c + r ⊙ (U_c h + b'_c))`, `h = (1 − z) ⊙ c + z ⊙ h`.

**dtypes.** f32: `rows·cols·taps` values. Q15 per-row: `f32 scale[rows]`, then `i16
q[rows][cols][taps]`, value `q · scale[row] / 32767`. Q7 per-row: `f32 scale[rows]`, then `i8`
values, value `q · scale[row] / 127`. Only weight matrices (roles 1, 2, 4, 5, 7, 16, 24, 25, 32,
40) may be quantised; biases and initial states are always f32. All f32 values (weights, scales)
must be finite. The DSP kernels are f32 only; Q forms save storage and the loader expands them
to f32 before the kernel. `soundconv` writes f32 unless `--quantize` is given.

Runtime status (informational): `sound-dsp` has kernels for WaveNet, LSTM, GRU and Linear;
`soundconv` still warns that GRU is for the reference only.

## 5. Impulse response, magic `OHSI`

Chunks: `IRHD` (required), `SAMP` (required), `LICN` (required), `META` (optional).

### 5.1 `IRHD` header (64 bytes)

| off | field | type | meaning |
|---|---|---|---|
| 0x00 | sample rate | u32 | Hz; the unit accepts only 48 000 |
| 0x04 | length | u32 | samples per channel, 1..2^20 |
| 0x08 | channels | u32 | 1 or 2 |
| 0x0C | sample type | u32 | 0 f32, 1 Q15 |
| 0x10 | phase | u32 | 0 as recorded, 1 minimum phase |
| 0x14 | normalisation | u32 | 0 none, 1 peak (max abs = 1), 2 energy (mean over channels of Σx² = 1) |
| 0x18 | applied gain | f32 | dB the converter applied in total (normalisation and user gain) |
| 0x1C | source rate | u32 | Hz of the source file |
| 0x20 | source length | u32 | samples of the source file |
| 0x24 | source format | u32 | bits per sample; bit 8 set for floating point |
| 0x28 | kept energy | f32 | 0..1, energy after trimming and fading / energy of the resampled source |
| 0x2C | leading trim | u32 | samples removed before the onset |
| 0x30 | peak | f32 | max abs sample (informational) |
| 0x34 | fade length | u32 | samples of the raised-cosine fade-out at the end |
| 0x38 | reserved | 8 bytes | |

### 5.2 `SAMP`

Channel-major. f32: `float[channels][length]`. Q15: `f32 scale[channels]`, then
`i16 q[channels][length]`, value `q · scale / 32767`, padded to 4 bytes. All values finite.

Energy normalisation makes the IR's broadband gain for white noise 0 dB, so IRs swap at equal
loudness; `applied gain` lets an editor show or undo it.

## 6. Pack, magic `OHSP`

Chunks in order: `PKHD`, `MANI`, optional `LICN` (pack-level notes, same layout as §3.1),
then one `ITEM` chunk per manifest entry, in manifest order.

`PKHD`: strings `name`, `version` (the pack author's version of the content; semantic
versioning recommended), `author`, `description`.

`MANI`: `count u32` (≤ 1024), then per entry:

| field | type | meaning |
|---|---|---|
| kind | u32 | 1 model, 2 IR, 4 drum kit, 5 wavetable set, 6 block preset bank, 7 patch (§11) |
| size | u32 | bytes of the item |
| flags | u32 | bit 0 redistributable (must equal the item's `LICN` flag) |
| reserved | u32 | 0 |
| sha256 | 32 bytes | SHA-256 of the item bytes |
| name | string | display name |
| category | string | library category (free text; `amp`, `pedal`, `cab`, …) |
| tags | string | comma-separated |

`ITEM`: a complete model, IR, kit, wavetable or preset-bank container, or a patch file (§11),
byte for byte as it would be stored as a file, and exactly `size` bytes long. Nested packs are not allowed.

Item identity: the first 16 bytes of the item's SHA-256, written as 32 lowercase hex digits.
Presets refer to models and IRs by this id, so the same content in two packs is one library
entry, and renaming a pack does not break presets.

Verification of a pack: container checksums; item count equals the entry count; for each item:
size, SHA-256, kind, its own container checksums, its full model/IR validation and its licence
rule; the entry's redistributable flag equals the item's; the pack's not-for-redistribution
flag is set exactly when any item is not redistributable. Duplicate items (same SHA-256) are
rejected by the writer.

## 7. Conversion (soundconv)

| input | rule |
|---|---|
| `.nam` WaveNet / LSTM / Linear | versions 0.5.x (newer minor versions with a warning). Weights are sliced in NAM order; the last WaveNet weight is `head_scale` (as NeuralAmpModelerCore reads it). Newer WaveNet keys (`groups`, `bottleneck`, `gating_mode`, `*_film`, `head1x1`, `layer1x1`, `condition_dsp`, `slimmable`, `secondary_activation`) are accepted only with their neutral values; anything else is refused with the key named. `Sequential` and `ConvNet` are refused. Missing `sample_rate` means 48 kHz (NAM spec). |
| RTNeural / AIDA-X JSON | one `lstm` or `gru` layer then one `dense` layer; Keras kernels are transposed to `[out][in]`, the LSTM kernel and recurrent kernel joined to `[4H][in+H]`. `in_skip`, `in_gain`, `out_gain` map to header fields. The JSON has no sample rate: 48 kHz unless `--sample-rate`. |
| WAV IR | RIFF/WAVE PCM 8/16/24/32-bit, float 32/64, WAVE_FORMAT_EXTENSIBLE. Resampled to 48 kHz with a Kaiser-windowed sinc evaluated per output sample (64 zero crossings, β = 12, passband to 95 % of the lower Nyquist; measured error < −100 dB for passband sines, aliases < −100 dB). Then optional lead trim, optional minimum phase (folded real cepstrum on an 8× FFT), tail trim by remaining energy (`--tail-db`, default 80 dB) and/or `--max-ms`, optional raised-cosine fade, normalisation (default energy). The energy lost by trimming and fading is reported as a percentage and in dB and stored as `kept energy`. |

Sources: NAM model file specification, <https://neural-amp-modeler.readthedocs.io/en/latest/model-file.html>;
NeuralAmpModelerCore (MIT) loaders for the weight order; RTNeural `model_loader.h` (BSD-3-Clause)
and AIDA-X `model_variant.hpp`/plugin (GPL-3.0) for the JSON form; SPDX specification 2.3 annex D;
FIPS 180-4 (SHA-256); Microsoft RIFF/WAVE and WAVE_FORMAT_EXTENSIBLE documentation. All read for
interoperability; no code copied.

## 8. Drum kit, magic `OHSK`

Rendered one-shot samples with their MIDI notes, plus the parameter preset of the engine block
that plays the same kit synthesised. Chunks: `KTHD`, then per sample `SMHD` + `SAMP` in sample
order, `PRST`, `LICN` (required), `META` (optional).

`KTHD` (32 bytes): `u32 sample rate` (48 000 on the unit), `u32 sample count` (1..128),
`u32 block type` (the engine block the preset is for: 50 = `drums`; 0 = none), `u32 parameter
count` (≤ 256), 16 reserved bytes.

`SMHD`: `string name`, `u32 MIDI note` (0..127, General MIDI drum map where one applies),
`u32 voice` (index of the block's voice the sample was rendered from), `u32 mode` (that
voice's mode, e.g. 0 rim / 1 bell for `perc`), `u32 length` (1..2^20).

`SAMP`: `f32 samples[length]`, mono, finite.

`PRST`: `f32 values[parameter count]` in the block's parameter order (open-helixlt-firmware
`dsp/proto/blocks.toml`). For `drums`: per voice level dB, tune semitones, decay factor and
pan, then master dB, pattern and sequencer. A host applying a kit sets the per-voice values
and master, and keeps the user's pattern and sequencer state.

The factory kits are rendered by `sound_ref::fwdrums`, the engine's own drum voices
(`soundconv content`).

## 9. Wavetable set, magic `OHSW`

Band-limited single-cycle frames in the engine wavetable synth's own layout
(that of open-helixlt-firmware before its sounds became modules). The synth copies the payload into its tables
instead of building its default set. Chunks: `WTHD`, `WTDT`, `LICN` (required), `META`
(optional).

`WTHD` (32 bytes): `u32 frames`, `u32 levels` (mip levels), `u32 len` (samples per cycle),
`u32 stride` (distance between tables, `len` plus wrap points), `u32 harmonics` (kept at
level 0), 12 reserved bytes. The engine refuses a set whose header differs from its own
layout, today 8 frames × 6 levels × 256 samples, stride 258.

`WTDT`: `f32 table[frames][levels][stride]`. Level L keeps min(127, 128 >> L) harmonics,
alias-free up to a fundamental of about 20 kHz / H. Each frame is scaled once from its level-0
peak (level 0 peaks at 1). The wrap points repeat the first samples: `t[len + k] = t[k]`.

## 10. Block preset bank, magic `OHSB`

Named parameter sets for one engine block type. The host applies one as a single parameter
write to the block's slot (no DSP support needed). Chunks: `PBHD`, one `PRSE` per preset,
`LICN` (required), `META` (optional).

`PBHD` (16 bytes): `u32 block type` (`type` in `dsp/proto/blocks.toml`), `u32 preset count`
(1..1024), 8 reserved bytes.

`PRSE`: `string name`, `string category`, `u32 count`, `f32 values[count]` in the block's
parameter order. Blocks only append parameters and never reorder them. So a preset written
for an older block sets its first `count` values and leaves the rest at their current values.

## 11. Patch (kind 7): the host firmware's preset file `OHPR`

A patch is a complete chain as a user picks it (guitar blocks, synth engine and effects, drum
kit and patterns, part mixer). It is not one of our containers: it is the host firmware's own
preset file, unchanged (open-helixlt-firmware `docs/preset-format.md` §3 and §3.1, reader
`ohfw_app::format::decode_preset`). In a pack it is an `ITEM` of kind 7.
Standalone on the FAT 8.3 USB drive it would be `/PATCHES/*.OHR`.

```text
magic "OHPR"  u16 version (1)  u16 0  u32 body length  body  u32 CRC-32 of everything before it
body = { u8 tag, u16 length, length bytes }*
```

The factory patches use these records: 0x01 name, 0x02 head (mode 0 guitar, 1 bass, 2 synth,
3 drums, 4 layer; layer parts; tempo), 0x03 block (chain order, ≤ 12), 0x10 synth, 0x11 synth
engine, 0x12 synth effect (≤ 4), 0x20 drums (swing, pattern chain), 0x21 drum kit, 0x22
pattern (≤ 8), 0x30 mixer. The host fills the records a patch leaves out (snapshots,
footswitches, expression) with its defaults. A block record is `u16 host block type, u8 DSP
(1/2), u8 on, 16-byte library item id, u8 n, n × f32` (values in the block type's parameter
order).

- **Block types** are the ids that the host had before its sounds became modules (e.g.
  0x0021 neural amp, 0x0030 cab IR, 0x0102 wavetable synth, 0x0103 6-op FM, 0x0200 drum kit),
  not engine types. Their parameters are the engine's (`dsp/proto/blocks.toml`).
  `crates/soundconv/data/fw-blocks.txt` pins both.
- **Content** is referenced by library item id, the first 16 bytes of the item's SHA-256
  (§6). A block preset from a bank (§10) is the bank's id with the preset index (u16,
  little-endian) in bytes 14–15.
- **Licence.** A patch holds parameter values and references only. It carries no `LICN` of
  its own and counts as redistributable; the content it refers to keeps its own licence.

Reference code: `crates/soundpack/src/ohpr.rs` (writer and checked reader) and
`crates/soundconv/src/patches.rs` (the factory patches, written by `soundconv content`).
No test plays the factory patches on the present firmware: the one that did went when the sounds became
modules.
