# USB drive mode

In drive mode the unit appears on the computer as a USB mass-storage disk holding the user's
packs (`docs/formats.md`), so content can be copied without any software. The disk is a FAT32
volume stored on the eMMC **outside every area of the storage map of spec 09** (helixLT
`specs/09-presets-and-storage.md`), and our
code refuses every address outside the volume. That is shown in the simulator, not on a unit. The host firmware's side is
in `open-helixlt-sdk` (eMMC window, USB MSC class).

## 1. Sector range

All numbers are 512-byte sectors (LBA), inclusive ranges.

| range | sectors | use |
|---|---|---|
| `0x2217EA – 0x221FFF` | 2 070 | guard (never accessed) |
| `0x222000` | 1 | drive descriptor, primary (§3) |
| `0x222001 – 0x2227FF` | 2 047 | firmware store, area B (never exposed over USB; used only after a valid claim) |
| **`0x222800 – 0x2A1FFF`** | **0x7F800 = 522 240 (255 MiB)** | **FAT32 volume, exposed to the computer as LBA 0 … 0x7F7FF** |
| `0x2A2000 – 0x2A27FE` | 2 047 | firmware store, area C (same rules) |
| `0x2A27FF` | 1 | not used |
| `0x2A2800 – 0x2A2FFE` | 2 047 | firmware store, area A (same rules) |
| `0x2A2FFF` | 1 | drive descriptor, copy |
| `0x2A3000 – 0x2A367B` | 1 660 | guard (never accessed) |

The claimed region is `0x222000 – 0x2A2FFF` (0x81000 sectors, 258 MiB), aligned to 1 MiB at
both ends; the exposed volume is aligned to 1 MiB.

### 1.1 Why this gap

The map of spec 09 §2 (every record partition at its full listed capacity, not just its image
size, plus all user and auxiliary volumes) leaves 16 unmapped gaps below `0x3B7607`
(computed for this document). The
largest by far is `0x2217EA – 0x2A367B` (532 114 sectors), between auxiliary volume A and
auxiliary volume B. The neighbours of the region:

| area | range | distance to the region |
|---|---|---|
| record 14 (factory presets) data at full capacity | `0x1A134E – 0x22174D` | 2 226 sectors below |
| auxiliary volume A | `0x22174A – 0x2217E9` | 2 070 sectors below |
| auxiliary volume B | `0x2A367C – 0x2A377B` | 1 660 sectors above |
| record 15 header | `0x2A3C06` | 3 078 sectors above |

Record 9's fixed 0x8000-sector read (the maker's firmware reads `0x1327C – 0x1B27B`, past the
listed 0x6000 capacity; learnt from that firmware, not verified on a unit) and the unmapped gap
`0x1D03E – 0x1DA7F` that spec 11 names for possible per-unit data are far below. The other gaps
are at most 9 184 sectors (4.5 MiB), too small to be useful.

## 2. Safety argument

1. **Disjoint from every mapped area.** The region is checked against the capacities of all 16
   record partitions, the record 9 read extension, the seven user/auxiliary volumes and the
   overlap of record 14's capacity with auxiliary volume A (spec 09 §2.1 note). Guards of
   ≥ 1 660 sectors (≥ 830 KiB) on both sides absorb any off-by-some in a driver.
2. **One choke point.** Every sector access of drive mode goes through one window in the eMMC
   driver (`emmc_map::WritePolicy::Window { first: 0x222800, sectors: 0x7F800 }` and a
   `SectorWindow` wrapper). For a request `(lba, n)` from the computer the window checks
   `lba < sectors` and `n <= sectors − lba` *before* adding `first`, in 64-bit arithmetic, and
   answers ILLEGAL REQUEST / LOGICAL BLOCK ADDRESS OUT OF RANGE otherwise. Reads are windowed
   too, so drive mode cannot disclose other areas. READ CAPACITY reports `0x7F7FF`. The
   firmware store runs of §1 have their own windows and are never reachable over USB.
3. **Addressing mode.** On devices of ≤ 2 GiB the controller takes byte addresses (the
   origin of this is not known any more). The window works in sectors and the conversion to the command
   argument happens after it, in the one driver function that already handles both modes
   (tested both ways).
4. **Unknown use of the gap.** No code of the original firmware is known to access this gap, but
   spec 11 §2 lists unmapped gaps as candidate locations for per-unit data (serial number), and
   spec 11 §4 asks users to back up all unmapped sectors before experiments. Therefore the region
   is **claimed only if it is unused**: before the first use the firmware reads all 0x81000
   sectors and requires that every byte has one and the same value (0x00 or 0xFF, the eMMC's
   erased state per EXT_CSD `ERASED_MEM_CONT`, or the factory fill). Any other content: drive
   mode is refused with a message giving the first non-uniform sector, and nothing is written.
   The fill value is recorded in the descriptor, so a release (§4) restores the gap exactly.
5. **Capacity.** EXT_CSD `SEC_COUNT` must be ≥ `0x3B7607` (the end of the mapped area); smaller
   devices refuse drive mode.
6. **Exclusive access.** While the computer owns the volume the firmware does not read or write
   it (no FAT driver mounted). When the computer ejects the disk (SCSI START STOP UNIT with
   LoEj), or USB is unplugged, the firmware waits for outstanding writes, then mounts the volume
   read-only and verifies each pack (`soundpack::Pack::parse`: CRCs, SHA-256 per item, licence
   rule) before adding it to the library. Damaged or unlicensed files are listed as rejected,
   never loaded.
7. **Power loss.** A power loss while the computer writes is expected to damage only the FAT volume (the
   computer's file system state; repaired by `fsck`/`chkdsk` or a re-format).
   Our code writes nowhere else (point 2); what a card does inside when it loses its power is not known.
8. **Returning to the original firmware.** The original firmware does not use the region as far
   as is known, and a release (§4) writes the original fill back.
   Whether it needs anything in the region to start is not known (UD-3).
9. **Not used:** eMMC boot partitions, RPMB and general-purpose partitions are never touched;
   only the user data area at the LBAs above.

## 3. Drive descriptor (sectors `0x222000` and `0x2A2FFF`)

Both copies identical, little-endian:

| off | size | field |
|---|---|---|
| 0x000 | 8 | magic `"OHDRIVE"` + `0x00` |
| 0x008 | 4 | version 1 |
| 0x00C | 4 | region first sector `0x222000` |
| 0x010 | 4 | region sectors `0x81000` |
| 0x014 | 4 | volume first sector `0x222800` |
| 0x018 | 4 | volume sectors `0x7F800` |
| 0x01C | 4 | original fill byte of the region (0x00 or 0xFF) |
| 0x020 | 4 | state: 1 claimed and formatted |
| 0x024 | 472 | zero |
| 0x1FC | 4 | CRC-32 (zlib) of bytes 0x000 – 0x1FB |

A descriptor is valid when magic, version, CRC and all four range fields equal the constants
above. The firmware uses the region when at least one copy is valid (and rewrites a damaged
copy from the other); with no valid copy it runs the claim procedure of §2 point 4.
A region whose descriptors name another volume size is therefore refused, and nothing is written: its
volume would count sectors that belong to the store.

## 4. Procedures

**Claim (first use):** capacity check → uniformity check of the whole region → write the
descriptor copy, then the primary → format the volume (§5) → expose.

**Enter drive mode:** from the unit's menu or the editor (OHEP `DRIVE_MODE`, docs/editor-protocol.md):
stop audio processing that reads content from the volume, unmount, re-enumerate USB with the
MSC interface (class 0x08, subclass 0x06 SCSI, protocol 0x50 bulk-only).

**Leave drive mode:** on eject or unplug: mount read-only, verify packs, rebuild the library
index, resume.

**Release:** only on explicit user request (menu, confirmed twice): write the recorded fill
byte over the whole region, descriptors last. This also erases the firmware store of §1 (its
presets), so the firmware offers to export them first.

## 5. Volume format

FAT32 "superfloppy" (no partition table: LBA 0 of the volume is the boot sector), which
Windows, macOS and Linux mount. Geometry for 0x7F800 sectors (formula of the Microsoft FAT
specification, "FAT: General Overview of On-Disk Format" v1.03):

| field | value |
|---|---|
| bytes per sector | 512 |
| sectors per cluster | 4 (2 KiB) |
| reserved sectors | 2 070 (so the data area starts at volume sector 4 096 = 2 MiB, 1 MiB aligned on the eMMC) |
| FATs | 2 |
| sectors per FAT | 1 013 |
| total sectors | 522 240 |
| data clusters | 129 536 (FAT32 requires ≥ 65 525; 4 KiB clusters would give at most 65 148, which is FAT16 by count, so 2 KiB is used) |
| root cluster | 2 |
| FSInfo / backup boot sector | sectors 1 / 6 |
| media | 0xF8 |
| volume label | `OHSOUNDS` |

Layout on the volume: `/PACKS/*.ohp`, `/MODELS/*.ohm`, `/IRS/*.ohi` (single items),
`/README.TXT` (what goes where; written at format time). Files elsewhere are ignored.

## 6. Open points

- UD-1 The uniformity check reads 258 MiB (about 6 s at the 51 MHz 8-bit bus); once per unit.
- UD-2 If a unit fails the uniformity check, a guided override (download a backup of the region
  through the editor first, then claim) could be added; not designed yet.
- UD-3 Whether the original firmware ever writes this gap (e.g. on factory reset) is not
  verified on a unit; the emulator (`open-helixlt-sim`) can log all eMMC accesses of the
  original firmware to confirm. Until then the uniformity check and the descriptor guard
  against both directions of surprise.
