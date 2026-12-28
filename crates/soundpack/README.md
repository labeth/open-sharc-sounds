# soundpack

<!-- ENGMODEL-OWNER-UNIT: FU-SND-PACK -->
<!-- ENGMODEL-LINKS: IF-SND-PACK, DO-SND-PACK, DO-SND-LICENCE -->

On-unit content formats: neural model (`OHSM`, `.ohm`), impulse response (`OHSI`, `.ohi`) and
pack (`OHSP`, `.ohp`) containers, licence/provenance and metadata chunks. Normative spec:
`docs/formats.md`. `no_std` + `alloc` (feature `std` on by default only adds `std::error::Error`),
so the host firmware can verify packs with the same code.

## Coverage

| area | modelled | tests |
|---|---|---|
| container | header, directory, 16-byte chunk alignment, CRC-32 per chunk and header, versioning, sector-padded input | every covered byte flipped is detected; every truncation rejected; unknown major rejected |
| licence | SPDX expression syntax, acceptance rule, personal-use flag ↔ container flag | valid/invalid expressions, rule cases, round trip |
| model | WaveNet (multi-array, gated, head bias), LSTM (multi-layer, initial state), GRU (reset-after), Linear; canonical NAM order; f32, Q15/Q7 per-row | round trip of every architecture, connectivity rules, quantisation error bound, licence refusal |
| IR | 48 kHz check, mono/stereo, f32/Q15, phase/normalisation/trim provenance | round trip, Q15 error bound, rejects ragged/non-finite |
| pack | manifest, SHA-256 per item, item ids, redistribution flags | swapped item with valid CRCs caught by SHA-256, personal-use pack marking |

Not modelled: compression, signatures (no key infrastructure yet), streaming parse without
`alloc`. Checksums: CRC-32 (zlib) and SHA-256 (FIPS 180-4), implemented here and tested
against the standard vectors.
