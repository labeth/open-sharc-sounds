# Models trained by this project

Factory and test content: the NAM blocks of the factory patches (soundconv content,
`crates/soundconv/src/patches.rs`) and the run-time model tests (tests/nam_render.rs). Every
model here is trained by us on our own generated signals through our own reference amps. They
contain no captures, recordings or third-party data.

Licence: GPL-3.0-or-later, like the rest of the repository. The repository's .gitignore
excludes `*.nam` (to keep third-party captures out) except for this directory. Only models
trained by this project, with their provenance recorded here, belong in it.

## Training material

`sound_ref::di::performance(instrument, 60 s, seed 1)` is a generated DI performance: what a
guitar or bass sends into an amp. It uses Karplus-Strong strings with fractional-delay tuning
and glides, a pluck-position comb, a pickup resonance and level, and pick-noise or finger
excitations. Bass strings are darker and bass notes are weighted towards the low end. The
performance has six sections:

1. single notes over the whole range (guitar E2–E6, bass E1–G4);
2. strummed chords;
3. palm mutes;
4. slides;
5. dynamics from very soft to very hard, picked;
6. the same with the fingers.

The sections cycle through several pickup tones (guitar: neck and bridge single-coil,
humbucker; bass: neck, bridge). The level is set so the 99.9th percentile of |x| is 0.5, with
a soft limit below full scale.

Training: `sound-bench train-di OUT.nam ARCH TARGET 1500`
(`sound_ref::train::train_wavenet_batched`).
- **Minibatches:** each step takes 16 random segments of 8192 samples, each preceded by the
  model's receptive field, whose outputs are not counted. This is exact, because a WaveNet's
  output depends only on its receptive field of input.
- **Optimiser:** Adam with learning rate 3e-3, seed 7, ESR loss; segment gradients on 3
  threads.
- **Held-out sets:** a 12 s DI performance (seed 2), and the earlier models' pluck held-out
  sequence (`pluck_sequence` / `bass_pluck_sequence(36000, 48000, 2, 0.8)`).
- **Scoring:** `sound-bench esr MODEL.nam TARGET` prints both.

### GPU trainer

`crates/sound-bench/gpu/train_nam_gpu.py` trains the same model on an NVIDIA GPU.
- **Model:** neural-amp-modeler's own WaveNet (MIT). The environment is pinned in
  `crates/sound-bench/gpu/requirements-gpu.lock`: torch 2.14.1+cu126, neural-amp-modeler
  0.13.0, Python 3.12, in a uv venv outside the repository.
- **Start:** NAM loads the CPU trainer's initial model, `init.nam` (seed 7, written by
  `sound-bench export-di DIR ARCH TARGET` together with the WAV pairs). The weight layout is
  therefore the one our runtime loads.
- **Output:** the trained weights are written back into that classic 0.5.4 file. NAM 0.13's
  own exporter writes format 0.7.0, which our runtime does not load.
- **Method:** the CPU trainer's (exact receptive-field-prefixed segments, batch ESR, Adam 3e-3)
  in float32. `--decay F` lets the learning rate fall exponentially to F times its start
  value.
- **Layout check:** on the same GPU-trained file, NAM's held-out ESR (0.2961 / 0.2164) matches
  our Rust runtime's (`sound-bench esr`: 0.2961 / 0.2166).
- **Speed:** on a GPU, 1500 steps of a nano model take 105 s. The CPU trainer
  took about 2.7 h on a busy computer, about 90× slower.
- **`--graph`:** captures the whole step as one CUDA graph: segment draw, forward, backward,
  capturable Adam and the learning-rate decay. The host then only replays it, so a run needs
  almost no CPU. At the same seed it reproduces the eager run's ESRs to the printed digits.
  A nano step takes 16.6 ms instead of 82.6 ms, and 10000 steps take 161 s.
- **`--config CFG.json`:** trains another architecture (a 0.5.4 `config` object) on the same
  material. The initial weights are drawn the way `WaveNet::random` draws them (uniform within
  1/sqrt(fan-in), head scale 0.02): the same distribution from a different generator.
  docs/nam-models.md uses this for its architecture sweep.

The CPU trainer stays the reproducible fallback (binary64, deterministic).

    sound-bench export-di DIR nano light
    python -I crates/sound-bench/gpu/train_nam_gpu.py DIR OUT.nam 10000 --decay 0.05

## Results: held-out ESR

All numbers are computed by our runtime (`sound-bench esr`), from the warm state: the model
has heard silence for one receptive field (`WaveNet::warm_state`, NAM's `pad_start`).
`tests/nam_ref.rs` checks that our inference matches NAM's own implementation on every model,
within 1e-4 of the output RMS; it measures at most 5e-5.
- **Earlier:** 1.5 s of `pluck_sequence`, `sound-bench train-nam … 800 1.5`, full sequence
  from zero state, 800 steps. Files in git history, sha256 below.
- **CPU 1500:** this training material with the Rust trainer, 1500 steps.
- **GPU 1500:** the GPU trainer with the same data, init and steps.
- **GPU 10k:** the GPU trainer, 10000 steps with `--decay 0.05`. These are the files kept.

Held-out DI ESR:

| model | earlier | CPU 1500 | GPU 1500 | GPU 10k (kept) |
|---|---|---|---|---|
| light-amp-nano | 0.213 | 0.026 | 0.032 | **0.017** |
| bass-amp-nano | 0.201 | 0.037 | 0.040 | **0.021** |
| light-amp-feather | 0.176 | – | – | **0.0089** |
| bass-amp-feather | 0.197 | – | – | **0.021** |
| clean-amp-nano | – | – | – | **0.0030** |
| high-gain-amp-nano | – | – | – | **0.044** |

Held-out pluck ESR:

| model | earlier | CPU 1500 | GPU 1500 | GPU 10k (kept) |
|---|---|---|---|---|
| light-amp-nano | 0.044 | 0.045 | 0.058 | **0.033** |
| bass-amp-nano | 0.041 | 0.056 | 0.059 | **0.046** |
| light-amp-feather | 0.021 | – | – | **0.0135** |
| bass-amp-feather | 0.043 | – | – | **0.042** |
| clean-amp-nano | – | – | – | **0.0016** |
| high-gain-amp-nano | – | – | – | **0.13** |

- **Earlier models:** they fit their narrow pluck material but do 9 to 22 times worse on
  varied playing. The new ones are better on both sets, except bass nano on the pluck set
  (0.046 against 0.041).
- **Bass gap, closed:** in the first DI round, bass DI had only 14 % of its level below
  100 Hz (the pluck set has 80 %), and the bass models scored 0.6 on the pluck set. Finger
  excitation, darker bass picking and low-weighted bass notes closed that gap.
- **CPU vs GPU:** at equal steps the two trainers reach about the same quality (0.026 vs 0.032,
  0.037 vs 0.040). The GPU's speed is what allows 10000 steps.
- **High-gain amp:** three saturating stages are the hardest target for a nano model.
- **Earlier figures:** before the warm state existed, the evaluation started from all-zero
  histories. The start-up transient that adds raised the clean model's pluck ESR from 0.0016
  to 0.012.

## The models

All are NAM WaveNets in NAM JSON 0.5.4 layout at 48 kHz: "nano" (842 weights), "feather"
(3026 weights, histories of about 21K words at B=32, see docs/budgets.md), or the smaller
clean-amp candidates (docs/nam-models.md). The targets are our
reference amps (sound_ref::patch). Those are our own blocks, partly ported from Guitarix
(GPL-2.0-or-later, see docs/third-party.md).

### light-amp-nano.nam

- **Target:** `LightAmp::amp_cab`: gate, two 12AX7 stages, tweed-style tone stack, power
  stage and a generated 1024-tap cab IR (`patch::cab_ir`).
- **Training:** `sound-bench export-di D nano light`, then
  `train_nam_gpu.py D light-amp-nano.nam 10000 --decay 0.05` (seed 7, batch 16).
- **Result:** last batch ESR 0.0112. 818 s on the GPU.
- **File:** sha256 `ccd54b07dda49cf2edd78367f384d60a3ed2314443612d4e3c9a9243e942433e`.
- **Earlier file:** sha256 `2b6eb2735e44f952c205a93f7478775166845b8db12d67e1ed55458f1c00c0a2`
  (`train-nam … 800 1.5`, training ESR 0.0078).

### bass-amp-nano.nam

- **Target:** `BassAmp`: 30 Hz high-pass, a compressor, a 12AX7 stage, the tweed-style tone
  stack voiced for bass, a power stage and the generated 4x10 bass cab (`cab-4x10-bass`).
- **Training:** `sound-bench export-di D nano bass`, then
  `train_nam_gpu.py D bass-amp-nano.nam 10000 --decay 0.05` (seed 7, batch 16).
- **Result:** 526 s on the GPU.
- **File:** sha256 `805810b1430a48e4534cc6d0ee0de16ad4845498a81f26078ec7cdfb832feced`.
- **Earlier file:** sha256 `4d9a588fd161670e25caa15b8c3bcbea372d3e53b58f6a4c76052485c402168e`.

### clean-amp-nano.nam

- **Target:** `CleanAmp`, our high-headroom clean amp: one low-gain 12AX7 stage, the
  clean-style tone stack (scooped mid, bright), a lightly driven power stage and the
  generated 2x12 open-back cab (`cab-2x12-open`).
- **Training:** `sound-bench export-di D nano clean`, then
  `train_nam_gpu.py D clean-amp-nano.nam 10000 --decay 0.05` (seed 7, batch 16).
- **Result:** last batch ESR 0.0019. 691 s on the GPU, with 3 other jobs running.
- **File:** sha256 `f6902bd862c3eb59a8504a7be2cfad27ee89c468d7d5055d89585ae6a258514f`.

### high-gain-amp-nano.nam

- **Target:** `HighGainAmp`, our high-gain amp:
  - a noise gate;
  - a 120 Hz high-pass for a tight low end;
  - three 12AX7 stages with 100 Hz coupling high-passes between them;
  - the modern high-gain style tone stack;
  - a driven power stage;
  - the generated 4x12 closed-back cab (`cab-4x12-closed`).
- **Training:** `sound-bench export-di D nano highgain`, then
  `train_nam_gpu.py D high-gain-amp-nano.nam 10000 --decay 0.05` (seed 7, batch 16).
- **Result:** last batch ESR 0.048. 689 s on the GPU, with 3 other jobs running.
- **File:** sha256 `6590bc4867c0753d0ff6448332c2fd17cab09c330cfb79a9deb847a155acdeef`.

### clean-amp-4x7-2x3.nam and clean-amp-4x7-2x10.nam

These are cheaper candidates for the clean amp (docs/nam-models.md). The factory patches with the
clean amp (Clean Shimmer, Ambient Wash, Guitar Over Pad) use clean-amp-4x7-2x3 (2026-11-28);
clean-amp-nano stays in the factory content.
- **Target:** `CleanAmp`, as for clean-amp-nano.
- **Architectures:** two arrays of k = 3 Tanh layers.
  - First array: 4 channels, dilations 1..64.
  - Second array: 2 channels, dilations 128, 256, 512 (4x7-2x3); or those followed by 1..64
    (4x7-2x10).
  - 622 / 776 weights; 23,850 / 32,145 cycles per block at B=32, against 35,700 for nano.
- **Training:** `sound-bench export-di D nano clean`, then
  `train_nam_gpu.py D OUT 10000 --decay 0.05 --graph --config CFG.json --seed 1` (4x7-2x3) or
  `--seed 3` (4x7-2x10). These are the best held-out DI of seeds 7, 1, 2, 3. The init is drawn
  as `WaveNet::random` draws it.
- **Held-out ESR, DI / pluck:**
  - 4x7-2x3: 0.0030 / 0.0021.
  - 4x7-2x10: 0.0025 / 0.0011.
  - The kept nano: 0.0030 / 0.0016.
- **Files:** sha256
  - clean-amp-4x7-2x3.nam: `80ee8f2d1850fac73b3a90e7d195357338c285197a38b9537ddd1ca1f61fa864`
  - clean-amp-4x7-2x10.nam: `08ffd647cfd81620af0da4f4bae9c6a58f0b00ca0260f1b44928cb350ecf2a09`

### light-amp-feather.nam and bass-amp-feather.nam

- **Targets:** as for the nano models above.
- **Training:** `sound-bench export-di D feather light|bass`, then
  `train_nam_gpu.py D OUT 10000 --decay 0.05` (seed 7, batch 16), about 830 s each on the GPU
  with 3 other jobs running.
- **Last batch ESR:** 0.0109 (light), 0.0117 (bass).
- **Files:**
  - light-amp-feather.nam: sha256
    `b90bd565ffccdc6ada84090110ddde06ce59e17c635ee1b908b2e91c3072a3c4`.
    Earlier: `b29781b1f7715dc98e400b4b195c03b3091e3f8c16e826bb8863f09aec2c9cce`.
  - bass-amp-feather.nam: sha256
    `df8526956a8ca6120a286cf622f3b10b5b777ab405c09a686f2e920bcb631fac`.
    Earlier: `b2f12105cc0a7dcfa6335e70c07a9a7dc01733308ece79b697cde408083f189d`.

GPU runs are float32 on CUDA. Rerunning gives close but not bit-identical weights. The CPU
trainer (`sound-bench train-di`, binary64) is deterministic up to the platform's libm.

