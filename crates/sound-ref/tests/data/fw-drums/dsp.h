/* SPDX-License-Identifier: GPL-3.0-or-later
 * Engine-wide configuration of the DSP audio engine (both ADSP-21469 DSPs run the same image).
 *
 * Plain C: every file outside engine/hw_*.c and asm/ also compiles on the build host, so the
 * simulator tests can compare the SHARC build of a block with a host build of the same source.
 * Words: CHAR_BIT is 32 on the SHARC (docs/abi.md of open-sharc-toolchain), so sizes are in
 * 32-bit words there; code never relies on bytes.
 */
#ifndef DSP_H
#define DSP_H

#include <stdint.h>

/* Sample rate (spec 05 §1: 48 kHz, fixed). */
#define DSP_FS        48000
#define DSP_FS_F      48000.0f

/* Block size in samples. 32 samples = 0.667 ms; the reasons and the latency budget are in
 * docs/dsp-engine.md ("Block size"). Must be even (the sounds kernels process SIMD pairs). */
#define DSP_BLOCK     32

/* Buffer namespace of the graph (docs/dsp-protocol.md "Buffers"). Every buffer holds one
 * block of one channel. */
/* DDR2 internal-bank geometry of the board's controller set-up (board/ddr2.ext DDR2CTL0,
 * page interleaving, DDR2ADDRMODE 0, HWR 4-92): one page (row of one bank) is 256 16-bit
 * columns = 128 words, and consecutive pages go to consecutive banks. Two buffers walked at
 * the same index stay in different banks when their distance is DDR2_BANK_APART modulo
 * DDR2_PAGE_WORDS x 8: two pages, so banks differ by 2 for 8-bank and for 4-bank parts.
 * tools/ddr2_check.py checks these against board/ddr2.ext. */
#define DDR2_PAGE_WORDS  128u
#define DDR2_BANK_APART  (2u * DDR2_PAGE_WORDS)
#define DDR2_BANK_CYCLE  (8u * DDR2_PAGE_WORDS)

#define BUF_ZERO       0     /* always silence; writes to it are discarded */
#define BUF_NULL       1     /* write-only scratch */
#define BUF_HW_IN      2     /* 16: converter inputs, in the order of the graph (DSP 1) */
#define BUF_HW_OUT     18    /* 16: converter outputs, in the order of the link (DSP 2) */
#define BUF_USB_IN     34    /* 8: from the host's I2S0 (USB playback, host -> DSP) */
#define BUF_USB_OUT    42    /* 8: to the host's I2S0 (USB record, DSP -> host) */
#define BUF_LINK_IN    50    /* 16: from the other DSP over the link port */
#define BUF_LINK_OUT   66    /* 16: to the other DSP over the link port */
#define BUF_GENERAL    82    /* first freely usable buffer */
#define BUF_COUNT      192

#define HW_IN_CH       16
#define HW_OUT_CH      16
#define USB_CH         8
#define LINK_CH        16

/* Parts (docs/dsp-protocol.md): events (notes, controls) are delivered to the blocks of a part. */
#define PART_GUITAR    0
#define PART_SYNTH     1
#define PART_DRUMS     2
#define PART_COUNT     4

#endif
