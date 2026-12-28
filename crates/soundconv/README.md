# soundconv

<!-- ENGMODEL-OWNER-UNIT: FU-SND-CONV -->
<!-- ENGMODEL-LINKS: IF-SND-CONV-CLI, FLOW-SND-USER-CONTENT, DO-SND-NAM-MODEL -->

CLI that turns user content into `soundpack` containers (`docs/formats.md` §7).

    soundconv model amp.nam -o amp.ohm --licence CC-BY-4.0 --author "Name" --source-url URL
    soundconv model aidax.json -o amp.ohm --personal-use
    soundconv ir cab.wav -o cab.ohi --licence CC0-1.0 --min-phase --max-ms 200 --fade-ms 5
    soundconv pack -o my.ohp --name "My pack" --version 1.0.0 amp.ohm cab.ohi
    soundconv import cab.wav -o cab.ohi --licence CC-BY-4.0 --author "Name" --source-url URL [--bundle my-pack/ATTRIBUTION.md]
    soundconv content -o out/     # our factory content: generated cab IRs, self-trained models, factory.ohp
    soundconv info my.ohp
    soundconv budget amp.nam

Run `soundconv help` for all options.

## Coverage

| feature | status | tests (self-generated content only) |
|---|---|---|
| `.nam` WaveNet / LSTM / Linear 0.5.x | done; newer WaveNet extensions refused unless neutral | ramp-weight files check the slicing order exactly; error cases |
| RTNeural / AIDA-X LSTM, GRU + dense, `in_skip`, `in_gain`, `out_gain` | done | index-coded kernels check every transpose |
| WAV 8/16/24/32 PCM, 32/64 float, extensible | done | round trip of every format, odd-chunk padding |
| resampling (Kaiser sinc, any ratio) | done | passband error < −100 dB at 44.1/88.2/96/32 kHz → 48 kHz; alias rejection < −100 dB |
| minimum phase (cepstrum) | done | magnitude kept within 0.05 dB, partial-energy dominance, min-phase input unchanged |
| trimming (lead, tail energy, max length), fade, normalisation, energy-loss report | done | geometric-decay length, full pipeline numbers |
| licence check, `--personal-use` | done | CLI refusal, invalid SPDX, personal packs |
| `import`: strict third-party import (free GPL-3-compatible SPDX only, author + source URL required, sha256 recorded, `--bundle` writes the attribution file of the user's own pack, CC0 / CC-BY only; no third-party content is committed to this repository) | done | refusals for every rejected case, sha256 in the container, attribution row |
| `content`: factory content from sound-ref generators and the self-trained models | done | pack built, provenance, no staged files left, generic names |
| budget | analytic MAC/memory count; `sound-bench model … --json` called if installed (`SOUND_BENCH`) | MAC count by hand |

Not done: `.nam` `Sequential`/`ConvNet`, multi-layer RTNeural stacks, conv1d RTNeural layers,
stereo models. Dependencies: `serde_json` (MIT/Apache-2.0), see `docs/third-party.md`.
