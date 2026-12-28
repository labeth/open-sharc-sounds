/* SPDX-License-Identifier: GPL-3.0-or-later
 * Host <-> DSP protocol, our own design: docs/dsp-protocol.md is the specification, this file
 * its constants. Messages travel in the payload of link-layer payloads, each message wholly
 * inside one frame (no session layer).
 *
 * Host -> DSP:  word 0 = op << 24 | N (N = number of words after word 1)
 *               word 1 = target (slot number, or PROTO_NONE)
 *               word 2 = tag: bits 15..0 request tag, bit 16 = acknowledge wanted
 *               words 3 .. N+1 = operands
 * DSP -> host:  word 0 = message id, word 1 = payload length in words, then the payload.
 */
#ifndef PROTO_H
#define PROTO_H

#define PROTO_VERSION     1u
#define PROTO_NONE        0xFFFFFFFFu
#define PROTO_TAG_ACK     0x10000u

/* host -> DSP operations */
#define OP_HELLO            0x01u  /* dsp number (1, 2) */
#define OP_GRAPH_BEGIN      0x02u  /* fade out, clear the graph and its memory */
#define OP_GRAPH_END        0x03u  /* fade in the new graph */
#define OP_NODE_ADD         0x04u  /* target slot; type, part, flags, n_in, n_out, in ids, out ids */
#define OP_NODE_REMOVE      0x05u  /* target slot */
#define OP_PARAM_SET        0x06u  /* target slot; index, value f32, ramp ms f32 */
#define OP_PARAM_SET_MANY   0x07u  /* n, n x {slot, index, value f32} */
#define OP_BYPASS           0x08u  /* target slot; mode (BYP_*) */
#define OP_NODE_RESET       0x09u  /* target slot: clear tails */
#define OP_NOTE_ON          0x10u  /* part, note, velocity f32 */
#define OP_NOTE_OFF         0x11u  /* part, note */
#define OP_PITCHBEND        0x12u  /* part, semitones f32 */
#define OP_CONTROL          0x13u  /* part, control id, value f32 */
#define OP_ALL_NOTES_OFF    0x14u  /* part */
#define OP_TRANSPORT        0x18u  /* flags (TP_*), bpm f32, swing f32, position f32 (steps) */
#define OP_PATTERN_SET      0x19u  /* target slot; pattern, steps, voices, velocities packed 4/word */
#define OP_CHAIN_SET        0x1Au  /* target slot; n, pattern ids */
#define OP_COMMAND          0x1Bu  /* target slot; command, operands (looper, tuner) */
#define OP_RES_BEGIN        0x20u  /* resource id, kind, words */
#define OP_RES_DATA         0x21u  /* resource id, offset, data words */
#define OP_RES_END          0x22u  /* resource id */
#define OP_RES_FREE         0x23u  /* resource id, or PROTO_NONE for all */
#define OP_METER_SUB        0x28u  /* period ms, n, buffer ids */
#define OP_LOAD_SUB         0x29u  /* period ms (0 = off) */
#define OP_ECHO             0x7Eu  /* operands echoed */

/* DSP -> host messages */
#define MSG_HELLO           0x01u  /* version, dsp, block size, sample rate, number of types */
#define MSG_ACK             0x02u  /* tag, op, status (ST_*) */
#define MSG_METERS          0x03u  /* n, n x {buffer id, peak f32, rms f32} */
#define MSG_LOAD            0x04u  /* average %, peak %, overruns, blocks, longest link-service gap us,
                                    * dropped, link hand-off missed / waited / longest wait /
                                    * missed during graph builds / dropped by DSP 1 */
#define MSG_TUNER           0x05u  /* Hz, cents, note, confidence, smoothed Hz, smoothed cents */
#define MSG_STEP            0x06u  /* slot, step, pattern */
#define MSG_LOOPER          0x07u  /* state, position s, length s, capacity s (f32) */
#define MSG_LOG             0x08u  /* code, a, b */
#define MSG_ECHO            0x7Eu

/* Status codes of MSG_ACK. */
#define ST_OK               0u
#define ST_BAD_OP           1u
#define ST_BAD_SLOT         2u
#define ST_BAD_TYPE         3u
#define ST_NO_MEMORY        4u
#define ST_BAD_ARG          5u
#define ST_BAD_PARAM        6u

/* Bypass modes. */
#define BYP_ACTIVE          0u
#define BYP_BYPASS          1u
#define BYP_TRAILS          2u   /* bypass, tails of the block keep ringing out */

/* Node flags of OP_NODE_ADD. */
#define NF_ADD              1u   /* outputs add into their buffers (mix buses) */

/* Transport flags. */
#define TP_PLAY             1u
#define TP_SET_POSITION     2u
#define TP_SYNC             4u   /* position is the host's phase reference: follow it smoothly */

/* Looper commands (OP_COMMAND to a looper slot). */
#define LOOP_RECORD         1u
#define LOOP_OVERDUB        2u
#define LOOP_PLAY           3u
#define LOOP_STOP           4u
#define LOOP_UNDO           5u
#define LOOP_CLEAR          6u
#define LOOP_REVERSE        7u   /* operand: 0/1 */
#define LOOP_HALF_SPEED     8u   /* operand: 0/1 */
#define LOOP_ONCE           9u

/* Tuner command (OP_COMMAND to a tuner slot): enable (0/1), report period ms. */
#define TUNER_ENABLE        1u

#endif
