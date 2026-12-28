# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
"""A finished module in which one instruction is another one, as from a wrong compiler: a sum that is a difference.

The test of the comparison (test_on_dsp.py) needs such modules in every run, also when the compiler makes none."""
import struct
import zlib

HEAD = 32           # bytes before the directory of a file of the container (crates/soundpack/src/container.rs)
ENTRY = 16          # tag, offset, size, CRC-32
IMAGE_HEAD = 64     # bytes before the code in the image (crates/soundpack/src/dspx.rs)
WIDE = 6            # bytes of an instruction
# The computation in the low 23 bits of an instruction: Fn = Fx + Fy has the unit ALU (0) and this code, Fx - Fy the next.
COMPUTE, SUM, DIFFERENCE = 0x7FF000, 0x81 << 12, 0x82 << 12


# TRLC-LINKS: REQ-SND-933
def entry_of(file, tag):
    """Where the directory has a chunk."""
    count = struct.unpack_from("<I", file, 8)[0]
    return next(at for at in range(HEAD, HEAD + count * ENTRY, ENTRY) if file[at:at + 4] == tag)


# TRLC-LINKS: REQ-SND-933
def sums(file):
    """The numbers of the instructions that add two floats."""
    start = struct.unpack_from("<I", file, entry_of(file, b"DSPX") + 4)[0]
    code = start + IMAGE_HEAD
    count = struct.unpack_from("<I", file, start + 16)[0]
    words = (int.from_bytes(file[code + WIDE * k:code + WIDE * k + WIDE], "little") for k in range(count))
    return [k for k, word in enumerate(words) if word & COMPUTE == SUM]


# TRLC-LINKS: REQ-SND-933
def with_a_difference(file, k):
    """The file with a difference in place of the sum in instruction k, and with checksums that fit."""
    out, entry = bytearray(file), entry_of(file, b"DSPX")
    start, size = struct.unpack_from("<II", file, entry + 4)
    at = start + IMAGE_HEAD + WIDE * k
    word = int.from_bytes(out[at:at + WIDE], "little")
    out[at:at + WIDE] = (word ^ SUM ^ DIFFERENCE).to_bytes(WIDE, "little")
    struct.pack_into("<I", out, start + 12, zlib.crc32(out[start + IMAGE_HEAD:start + size]))
    struct.pack_into("<I", out, entry + 12, zlib.crc32(out[start:start + size]))
    first = HEAD + struct.unpack_from("<I", file, 8)[0] * ENTRY
    struct.pack_into("<I", out, 28, zlib.crc32(out[HEAD:first], zlib.crc32(out[:28])))
    return bytes(out)
