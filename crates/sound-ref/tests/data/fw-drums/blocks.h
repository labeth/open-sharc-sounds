/* SPDX-License-Identifier: GPL-3.0-or-later
 * Block type ids (protocol values, proto/blocks.toml is the table with every parameter).
 */
#ifndef BLOCKS_H
#define BLOCKS_H

#include "block.h"

/* utility */
#define T_GAIN        1
#define T_GAIN2       2
#define T_PAN         3
#define T_STRIP       4
#define T_MONO        5
#define T_EQ          6
#define T_TUNER       7
#define T_LOOPER      8
#define T_METRONOME   9
/* guitar */
#define T_GATE        20
#define T_DRIVE       21
#define T_AMP         22
#define T_CAB         23
#define T_CHORUS      24
#define T_DELAY       25
#define T_REVERB      26
#define T_TREMOLO     27
#define T_PHASER      28
#define T_NAM         29
/* bass */
#define T_BASSAMP     30
#define T_COMP        31
#define T_OCTAVER     32
#define T_ENVFILTER   33
#define T_LIGHTAMP    34
/* instruments */
#define T_SYNTH_VA    40
#define T_SYNTH_FM    41
#define T_SYNTH_WT    42
#define T_SYNTH_VA16  43
#define T_SYNTH_FM6   44
#define T_DRUMS       50

extern const blk_class blk_gain, blk_gain2, blk_pan, blk_strip, blk_mono, blk_eq;
extern const blk_class blk_tuner, blk_looper, blk_metronome;
extern const blk_class blk_gate, blk_drive, blk_amp, blk_cab, blk_chorus, blk_delay;
extern const blk_class blk_reverb, blk_tremolo, blk_phaser;
extern const blk_class blk_bassamp, blk_comp, blk_octaver, blk_envfilter;
extern const blk_class blk_synth_va, blk_synth_fm, blk_synth_wt, blk_synth_va16, blk_synth_fm6, blk_drums;
extern const blk_class blk_nam, blk_lightamp;

#endif
