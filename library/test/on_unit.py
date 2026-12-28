# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""Plays a built module with an item of the user's library on the simulated unit: the real engine image on both
DSPs, with its FIR accelerator, over the converters.

DSP_RENDER and ENGINE_LDR name dsp-render (open-helixlt-sim) and the engine image (open-helixlt-firmware)."""

import argparse
import array
import os
import re
import tempfile
from pathlib import Path

import sounds
from rig import FS

RENDER, IMAGE = os.environ.get("DSP_RENDER"), os.environ.get("ENGINE_LDR")
FULL = 1 << 23  # a 24-bit sample
MS = FS // 1000
# The engine sends and takes each word one bit clock after the frame sync (AUDIO_MFD_TX and AUDIO_MFD_RX of the
# firmware, REQ-FW-425), and the converters of dsp-render expect it with the sync: what the unit plays is heard at half
# its level, and what the guitar sends comes in at twice. With an effect the two cancel.
BITS_LATE = 1
HEARD = 0.5 ** BITS_LATE
CEILING = 0.95 * HEARD  # no output of the unit goes over it, as `read` gives it (limits.toml [guard] of the firmware)
RES_IR = 1  # block.h; 2 is a neural model
# The item is in memory and chosen before the graph with the module goes live.
GRAPH = """\
{ms} 1 graph_begin
{ms} 1 node 1 m1 0 0 in=in7 out=linkout0
{ms} 1 param 1 0 {resource} 0
{ms} 1 graph_end
"""
SCRIPT = """\
0 both load 20
0 1 module 1 {module}
0 1 resource 2 {kind} {item}
""" + GRAPH.format(ms=0, resource=2) + """\
0 2 graph_begin
0 2 node 1 gain2 0 0 in=linkin0,linkin0 out=out6,out7
0 2 graph_end
"""


# TRLC-LINKS: REQ-SND-813
def write(path, x):
    """A mono 24-bit WAV file."""
    data = b"".join(round(v * FULL).to_bytes(3, "little", signed=True) for v in x)
    fields = ((16, 4), (1, 2), (1, 2), (FS, 4), (FS * 3, 4), (3, 2), (24, 2))
    head = b"".join(n.to_bytes(size, "little") for n, size in fields)
    path.write_bytes(b"RIFF" + (36 + len(data)).to_bytes(4, "little") + b"WAVEfmt " + head
                     + b"data" + len(data).to_bytes(4, "little") + data)


# TRLC-LINKS: REQ-SND-813
def read(path):
    """The first of the two channels that dsp-render writes."""
    raw = path.read_bytes()[44:]
    return [int.from_bytes(raw[k : k + 3], "little", signed=True) / FULL for k in range(0, len(raw) - 5, 6)]


# A second item is in memory from the start. A new graph chooses it while the first one plays; the graph that
# plays refuses it (docs/sound-modules.md).
CHANGE_MS = 400
CHANGE = GRAPH.format(ms=CHANGE_MS, resource=3)
REFUSED = f"{CHANGE_MS} 1 param 1 0 3 0\n"


# TRLC-LINKS: REQ-SND-813
def play(source, response, x):
    """What the unit plays for x through the module with this impulse response."""
    with tempfile.TemporaryDirectory(prefix="snd-") as out:
        return render(Path(out), x, prepared(Path(out), source, response))


# TRLC-LINKS: REQ-SND-813
def play_two(source, responses, x):
    """What the unit plays when a new graph chooses the second of two impulse responses after CHANGE_MS."""
    with tempfile.TemporaryDirectory(prefix="snd-") as out:
        return render(Path(out), x, with_second(prepared(Path(out), source, responses[0]), responses[1], CHANGE))


# TRLC-LINKS: REQ-SND-813
def play_refused(source, responses, x):
    """What it plays when the graph that plays is told to choose the second one; DSP 1 has to refuse that."""
    with tempfile.TemporaryDirectory(prefix="snd-") as out:
        script = with_second(prepared(Path(out), source, responses[0]), responses[1], REFUSED)
        sound, refused = rendered(Path(out), x, script)
    if refused != ["1", "0"]:
        raise sounds.BuildError(f"dsp-render: refused messages {refused}, not one by DSP 1")
    return sound


# TRLC-LINKS: REQ-SND-813
def with_second(script, response, change):
    """The script, with a second item from the start and the lines of the change at the end."""
    item = script.with_name("second.f32")
    item.write_bytes(array.array("f", response).tobytes())
    first, rest = script.read_text().split("\n", 1)
    script.write_text(f"{first}\n0 1 resource 3 {RES_IR} {item}\n{rest}{change}")
    return script


# TRLC-LINKS: REQ-SND-813
def prepared(work, source, response):
    """The script for dsp-render, beside the built module and the item."""
    item = work / "item.f32"
    item.write_bytes(array.array("f", response).tobytes())
    return with_item(work, source, (RES_IR, item))


# TRLC-LINKS: REQ-SND-813
def with_item(work, source, item):
    """The same for an item that is a file already: (kind, path)."""
    kind, path = item
    module, script = work / "module.ohx", work / "script.txt"
    sounds.build(source, module)
    script.write_text(SCRIPT.format(module=module, kind=kind, item=path))
    return script


# TRLC-LINKS: REQ-SND-813
def render(work, x, script):
    """The sound; a BuildError if a DSP refuses a message."""
    sound, refused = rendered(work, x, script)
    if refused != ["0", "0"]:
        raise sounds.BuildError(f"dsp-render: refused messages {refused}")
    return sound


# TRLC-LINKS: REQ-SND-813
def rendered(work, x, script):
    """(the sound, how many messages each DSP refused)"""
    sound, told = played(work, x, ["--script", script])
    return sound, re.findall(r"^DSP \d:.* refused messages (\d+)$", told, re.MULTILINE)


# TRLC-LINKS: REQ-SND-813
def played(work, x, options):
    """(the sound, what dsp-render said) with these options for dsp-render"""
    wav, heard = work / "in.wav", work / "out.wav"
    write(wav, x)
    done = sounds.run([RENDER, "--ldr", IMAGE, "--in", f"dsp1:13:7={wav}",
                       "--out", f"dsp2:18={heard}:6,7", "--time", f"{len(x) // MS}ms", *options])
    told = done.stdout + done.stderr
    if done.returncode:
        raise sounds.BuildError(f"dsp-render: {told[-400:]}")
    return read(heard), told


# TRLC-LINKS: REQ-SND-813
def apart(got, want, longest=12 * MS):
    """(largest difference against the peak of `want`, delay in samples) at the delay that fits best."""
    top = max(range(len(want)), key=lambda k: abs(want[k]))
    delay = max(range(longest), key=lambda n: abs(got[top + n]))
    error = max(abs(a - b) for a, b in zip(got[delay:], want, strict=False))
    return error / abs(want[top]), delay


STEREO = ("in=in7 out=linkout0", "in=in7,in7 out=linkout0,linkout1")


# TRLC-LINKS: REQ-SND-787
def main():
    """For the tests of the studio: a sound with one side or two, an item, and files of 32-bit floats."""
    args = argparse.ArgumentParser(description=main.__doc__)
    args.add_argument("--stereo", action="store_true")
    args.add_argument("--kind", type=int, required=True)
    for name in ("source", "item", "sent", "heard"):
        args.add_argument(name, type=Path)
    a = args.parse_args()
    with tempfile.TemporaryDirectory(prefix="snd-") as out:
        script = with_item(Path(out), a.source, (a.kind, a.item))
        if a.stereo:
            script.write_text(script.read_text().replace(*STEREO))
        got = render(Path(out), array.array("f", a.sent.read_bytes()), script)
    a.heard.write_bytes(array.array("f", got).tobytes())


if __name__ == "__main__":
    main()
