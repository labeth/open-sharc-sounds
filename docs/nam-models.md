# NAM models: cost against accuracy

How much DSP time a factory NAM model needs for its sound. Two levers:
- **Kernel:** the WaveNet tanh. It costs every model the same share.
- **Architecture:** smaller WaveNets trained on the same material.

Cycle counts are from `sound-bench model FILE.nam --block 32`: the simulated ADSP-21469,
steady state, histories in block 1. Accuracy is held-out ESR:
- **DI:** the 12 s DI set, seed 2.
- **pluck:** the pluck sequence.

Both are as in `crates/sound-bench/models/README.md`. Cost does not depend on the weight
values.

## WaveNet tanh

Before, the WaveNet kernel used the LSTM's tanh. That is a (3,3) rational function in x²,
clipped at |x| = 7, with RECIPS plus two Newton steps: max error 9.1e-7, 20 instructions per
channel pair. In the small models the tanh pass was close to half of every layer:

| layer | conv | tanh | residual 1x1 | overhead |
|---|---|---|---|---|
| 2 channels, k = 3 | 10 | 20 | 5 | about 7 |
| 4 channels, k = 3 | 32 | 40 | 14 | about 9 |

All figures are cycles per sample.

The WaveNet kernel now has its own tanh, `sound_ref::act::tanh_wn` (kernel:
`sound_dsp::kern::tanh_loop_wn`).

- **Function:** x (p0 + p1 x² + p2 x⁴) / (1 + q1 x² + q2 x⁴) for |x| ≤ 5, and ±1 beyond, as hard
  saturation through the clip. The coefficients are in `TANH_WN_C`, fitted like the old
  function (`crates/sound-ref/tools/tanh_fit.py`, degrees 2/2). The rational function's max
  abs error is 4.8e-5.
- **Division:** a RECIPS seed r0 and one Newton step, folded into the result:
  y = (2 - q r0) (num r0).
- **Accuracy:** max abs error against tanh is 5.6e-5 with the simulator's seed (test
  `tanh_wn_error`).
- **Cost:** 14 instructions per channel pair with head accumulation, 13 without, against 20.

LSTM and GRU keep the precise function (`tanh_dsp`).

### RECIPS seed

With one Newton step the result depends on the seed. The real seed ROM is not published: the
manual (PGR 11-41) only promises 8-bit accuracy.
- **Simulator:** open-helixlt-sim models the table as the best seed for each
  input interval, 2 / (a + b), accurate to 1/257 < 2^-8 (open question #recips). The earlier
  model was accurate to only 5.6e-3.
- **Reference:** `act::recips_seed` reproduces that seed, so the kernel and the reference agree
  to float rounding.
- **Any 2^-8 seed:** for a seed anywhere within the documented 2^-8 bound, the tanh error
  stays below 6.4e-5. The Newton step leaves at most (2^-8)² = 1.5e-5 relative.
- **Test:** `crates/sound-ref/tests/tanh_seed.rs` runs the six trained models with seeds at
  both ends of the bound and with a random error on every call. The output moves by an ESR of
  at most 2.5e-9; the test requires below 1e-6. The hardware's real table cannot matter
  audibly.

### Effect on the trained models

Held-out ESR with the exact tanh and with `tanh_wn`, and the ESR between the two outputs:

| model | DI, exact / tanh_wn | pluck, exact / tanh_wn | output change (ESR) |
|---|---|---|---|
| light-amp-nano | 0.01702 / 0.01703 | 0.03301 / 0.03296 | 2.6e-7 |
| bass-amp-nano | 0.02069 / 0.02068 | 0.04642 / 0.04634 | 1.3e-7 |
| clean-amp-nano | 0.00297 / 0.00297 | 0.00163 / 0.00163 | 8.8e-8 |
| high-gain-amp-nano | 0.04359 / 0.04359 | 0.13218 / 0.13219 | 5.2e-8 |
| light-amp-feather | 0.00893 / 0.00894 | 0.01353 / 0.01353 | 7.3e-8 |
| bass-amp-feather | 0.02054 / 0.02053 | 0.04245 / 0.04241 | 4.3e-8 |

The training noise between initial seeds is ±30 % of ESR, and these changes are far below
it, so the models are not retrained. `tests/nam_ref.rs` keeps the 1e-4 match against NAM for
the exact arithmetic. For the DSP arithmetic it now allows 3e-3 of the RMS per sample and
requires an ESR below 1e-5 against NAM on its 4096-sample clip (measured: at most 1.4e-6).

A cheaper (1,2) variant saves one more instruction, but its output change is 30 times larger
(3e-5).

### Cycles

| model | before (20-instruction tanh) | now | change |
|---|---|---|---|
| nano | 40,042 cycles/block, 13.3 % | 35,700, 11.9 % | -10.8 % |
| feather | 124,494, 41.5 % | 115,781, 38.6 % | -7.0 % |
| lite | 270,563, 90.2 % | 257,543, 85.8 % | -4.8 % |
| nano, gated | 88,463, 29.5 % | 79,845, 26.6 % | -9.7 % |

All at B=32. The firmware's NAM kernels must be regenerated to get this, and their WCET
bounds redone.

## Smaller architectures

Every candidate was trained the way the kept models were:
- `train_nam_gpu.py DIR OUT 10000 --decay 0.05 --graph --config CFG.json`;
- the same 60 s DI material per amp;
- batch 16 × 8192.

The results show that the initial weights matter a lot. The same nano architecture, trained
from four inits, gives bass DI ESRs of 0.023 to 0.056. The promising candidates were
therefore trained from four inits (seeds 7, 1, 2, 3). The tables give:
- seed 7;
- the seed with the best held-out DI, together with its pluck result (pluck is the
  independent check);
- the median DI over seeds 1 to 3.

ESRs are NAM's exact-tanh inference, which agrees with our runtime (`sound-bench esr`) to the
printed digits.

### Names

- `n-AxL-BxM`: two layer arrays. The first has A channels and L layers with dilations
  1, 2, 4, …; the second has B channels and M layers.
  - The second array continues 128, 256, 512 and then restarts at 1, as in nano.
  - nano is `n-4x7-2x13`; feather is `n-8x7-4x13`.
- `s-AxL`: a single array.
- `k2`: kernel size 2; every other model has kernel size 3.

### Cycles

Cycles per block are simulated at B=32 with the 14-instruction tanh. The WCET column is the
simulated cycles × 1.85, an ESTIMATE: the ratio of the firmware's proven nano and feather
bounds to their measured heavy paths. A new architecture needs its own sharc-wcet bound
before it counts.

### light amp

The kept nano scores DI 0.0170, pluck 0.033.

| architecture | weights | cycles/block | WCET est. | DI / pluck, seed 7 | best seed DI / pluck | median DI |
|---|---|---|---|---|---|---|
| s-4x8 | 618 | 22,199 | 41K | 0.0376 / 0.0505 | | |
| n-4x7-2x3 | 622 | 23,850 | 44K | 0.0213 / 0.0273 | 0.0224 / 0.0362 | 0.0242 |
| n-2x7-2x13 | 454 | 24,645 | 46K | 0.0235 / 0.0534 | | |
| n-4x7-2x6 | 688 | 27,405 | 51K | 0.0171 / 0.0361 | 0.0177 / 0.0317 | 0.0225 |
| s-4x10 | 770 | 27,645 | 51K | 0.0239 / 0.0494 | | |
| n-4x7-2x10 | 776 | 32,145 | 59K | 0.0166 / 0.0379 | 0.0185 / 0.0201 | 0.0202 |
| **nano** | 842 | 35,700 | 66K | 0.0177 / 0.0230 | 0.0146 / 0.0329 | 0.0149 |
| n-4x10-2x10 | 1004 | 40,311 | 75K | 0.0161 / 0.0209 | | |
| n-6x7-2x13 | 1454 | 63,456 | 117K | 0.0132 / 0.0270 | | |
| f-6x7-4x13 | 2182 | 83,791 | 155K | 0.0103 / 0.0200 | | |
| feather (kept) | 3026 | 115,781 | 214K | 0.0089 / 0.0135 | | |

### bass amp

The kept nano scores DI 0.0207, pluck 0.046.

| architecture | weights | cycles/block | WCET est. | DI / pluck, seed 7 | best seed DI / pluck | median DI |
|---|---|---|---|---|---|---|
| n-4x7-2x3 | 622 | 23,850 | 44K | 0.0422 / 0.0669 | 0.0437 / 0.0885 | 0.0444 |
| n-2x7-2x13 | 454 | 24,645 | 46K | 0.0319 / 0.0554 | | |
| n-4x7-2x6 | 688 | 27,405 | 51K | 0.0426 / 0.0707 | 0.0372 / 0.0697 | 0.0397 |
| s-4x10 | 770 | 27,645 | 51K | 0.0297 / 0.0539 | | |
| n-4x10-2x3 | 850 | 32,016 | 59K | 0.0270 / 0.0556 | | |
| n-4x7-2x10 | 776 | 32,145 | 59K | 0.0353 / 0.0609 | 0.0314 / 0.0541 | 0.0356 |
| **nano** | 842 | 35,700 | 66K | 0.0330 / 0.0571 | 0.0284 / 0.0485 | 0.0312 |
| n-6x7-2x13 | 1454 | 63,456 | 117K | 0.0266 / 0.0498 | | |
| f-6x7-4x13 | 2182 | 83,791 | 155K | 0.0191 / 0.0420 | | |
| feather (kept) | 3026 | 115,781 | 214K | 0.0205 / 0.042 | | |

### clean amp

The kept nano scores DI 0.0030, pluck 0.0016.

| architecture | weights | cycles/block | WCET est. | DI / pluck, seed 7 | best seed DI / pluck | median DI |
|---|---|---|---|---|---|---|
| s-4x8 | 618 | 22,199 | 41K | 0.0129 / 0.0053 | | |
| **n-4x7-2x3** | 622 | 23,850 | 44K | 0.0042 / 0.0023 | **0.0030 / 0.0021** (seed 1) | 0.0038 |
| n-4x7-2x6 | 688 | 27,405 | 51K | 0.0047 / 0.0028 | 0.0035 / 0.0020 | 0.0044 |
| **n-4x7-2x10** | 776 | 32,145 | 59K | 0.0030 / 0.0019 | **0.0025 / 0.0011** (seed 3) | 0.0028 |
| nano | 842 | 35,700 | 66K | 0.0029 / 0.0023 | 0.0032 / 0.0021 | 0.0033 |
| n-6x7-2x13 | 1454 | 63,456 | 117K | 0.0018 / 0.0010 | | |
| f-6x7-4x13 | 2182 | 83,791 | 155K | 0.0007 / 0.0006 | | |

### high-gain amp

The kept nano scores DI 0.0436, pluck 0.132.

| architecture | weights | cycles/block | WCET est. | DI / pluck, seed 7 | best seed DI / pluck | median DI |
|---|---|---|---|---|---|---|
| n-4x7-2x3 | 622 | 23,850 | 44K | 0.0772 / 0.2341 | 0.0858 / 0.2122 | 0.0874 |
| n-2x10-2x10 | 454 | 24,648 | 46K | 0.0611 / 0.1772 | | |
| n-4x7-2x6 | 688 | 27,405 | 51K | 0.0757 / 0.1752 | 0.0615 / 0.2143 | 0.0704 |
| n-4x7-2x10 | 776 | 32,145 | 59K | 0.0536 / 0.1548 | 0.0522 / 0.1443 | 0.0529 |
| **nano** | 842 | 35,700 | 66K | 0.0421 / 0.1302 | 0.0395 / 0.1335 | 0.0486 |
| n-4x10-2x10 | 1004 | 40,311 | 75K | 0.0296 / 0.1246 | | |
| n-6x7-2x13 | 1454 | 63,456 | 117K | 0.0302 / 0.1183 | | |
| f-6x7-4x13 | 2182 | 83,791 | 155K | 0.0146 / 0.0504 | | |

### Dead ends

Seed 7 only, all four amps:
- **Kernel size 2:** s-2x12k2 is worse than s-2x10 at a higher cost. The 4-channel k2 variants
  (s-4x11k2, s-4x12k2, n-4x10-2x10k2) were measured for cost only and not trained.
- **2-channel-only models (s-2x10, s-2x20):** too weak.
- **6 channels:** a 6-channel layer costs about 2.3 times a 4-channel one (three SIMD pairs,
  each with 18 conv MACs instead of 12). The 6-channel models only pay off near feather's
  accuracy.

### Recommendation

The threshold is the kept model's held-out DI ESR plus 10 %, with pluck not clearly worse. No
other threshold is defined.

- **clean amp: a cheaper model qualifies.** clean-amp-4x7-2x3.nam (seed 1) is -33 % cycles
  and -41 % history memory. Its DI ESR equals the kept nano's (0.0030 against 0.0030). Its
  pluck is 0.0021 against 0.0016, both far below audibility for a clean amp. The zero-risk
  choice is clean-amp-4x7-2x10.nam (seed 3): -10 % cycles, and better than the kept nano on
  both sets (0.0025 / 0.0011). Both files are in crates/sound-bench/models. Decided
  (2026-11-28): the factory clean-amp patches (Clean Shimmer, Ambient Wash, Guitar Over Pad)
  use clean-amp-4x7-2x3; clean-amp-nano stays in the factory content.
- **light, bass and high-gain: keep nano.** At equal training luck (median DI over seeds), no
  cheaper architecture comes within 10 % of nano:
  - light: 0.0202 for n-4x7-2x10 against 0.0149;
  - bass: 0.036 against 0.031;
  - high-gain: 0.053 against 0.049.
- **Retraining nano with more seeds** gives better models at the same cost, for instance light
  DI 0.0146 (seed 3) against the kept 0.0170. Pluck is about equal (0.033), so that is not a
  clear win either.
- **Improving the high-gain amp:** n-4x10-2x10 (+13 % cycles: DI 0.030, pluck 0.125) and
  f-6x7-4x13 (+135 %: 0.015 / 0.050) are on the front, if the high-gain amp needs more
  accuracy rather than less cost.

The firmware cost of a new architecture:
- its own generated kernel, about 390 instructions of code;
- an ARCH row and descriptor in the firmware's NAM block;
- a sharc-wcet entry with a heavy-path run.

So one extra architecture for one amp is only worth it where the saving is large, as it is
for the clean amp's 4x7-2x3.
