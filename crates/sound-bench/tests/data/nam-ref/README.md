# NAM reference outputs

neural-amp-modeler's own WaveNet output for each model in crates/sound-bench/models on the
cross-check clip (`sound_bench::namref::input`, 4096 samples of generated DI), with NAM's zero
pre-padding of a receptive field. The format is little-endian f32. tests/nam_ref.rs compares
our inference against these files.

The files were written by:

    sound-bench nam-ref-input G.wav guitar
    sound-bench nam-ref-input B.wav bass
    python -I crates/sound-bench/gpu/nam_reference.py \
        crates/sound-bench/models G.wav B.wav crates/sound-bench/tests/data/nam-ref

The Python environment is crates/sound-bench/gpu/requirements-gpu.lock (neural-amp-modeler 0.13.0,
torch 2.14.1, run on the CPU in float32). The files hold no third-party data: they are our
models' outputs on our generated input. Regenerate them whenever a model changes.

Licence: GPL-3.0-or-later.
