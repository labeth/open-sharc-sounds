# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-BENCH
"""NAM reference outputs for the inference cross-check (sound_bench::namref, tests/nam_ref.rs).

For every model in crates/sound-bench/models, run neural-amp-modeler's own WaveNet (the pinned
requirements-gpu.lock environment, on the CPU, float32) on the cross-check clip
(``sound-bench nam-ref-input CLIP.wav guitar|bass``), with NAM's zero pre-padding of a
receptive field. The output goes to tests/data/nam-ref/<model>.f32 (little-endian f32).

    python nam_reference.py MODELS_DIR GUITAR_CLIP.wav BASS_CLIP.wav OUT_DIR
"""
import glob
import json
import os
import sys

import numpy as np
import torch
from nam.models._from_nam import init_from_nam

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from train_nam_gpu import nam013_config, read_wav


# TRLC-LINKS: REQ-SND-002
def main():
    models, guitar, bass, out = sys.argv[1:5]
    clips = {"guitar": read_wav(guitar), "bass": read_wav(bass)}
    for path in sorted(glob.glob(f"{models}/*.nam")):
        name = os.path.basename(path)[:-4]
        m = init_from_nam(nam013_config(json.load(open(path)))).eval()
        x = clips["bass" if name.startswith("bass") else "guitar"]
        with torch.no_grad():
            y = m(torch.tensor(x), pad_start=True).numpy().astype("<f4")
        y.tofile(f"{out}/{name}.f32")
        print(f"{name}: {len(y)} samples, rms {float(np.sqrt(np.mean(y**2))):.4f}")


if __name__ == "__main__":
    main()
