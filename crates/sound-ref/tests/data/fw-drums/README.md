# Pinned firmware drum sources

Copies of open-helixlt-firmware (same owner, GPL-3.0-or-later):
dsp/blocks/drums.c and blocks.h, dsp/include/{block,dsp,proto}.h,
dsp/lib/{dmath,filt,drm_kern,amp_kern}.{c,h}. Do not edit them; refresh them all together
from a newer firmware commit when the engine's drums change.

`harness.c` is ours. It `#include`s drums.c, stubs the engine symbols it needs (and defines hf/hf01 as engine/proto.c does), and writes
one full-velocity hit per voice (both perc modes), the mono voice output before the pan
stage. `tests/fw_drums.rs` compiles it with the system C compiler as the firmware's host
build (`-DDSP_HOST`, no FP contraction) and compares it bit for bit with
`sound_ref::fwdrums`.
