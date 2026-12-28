// Pinned reference: open-helixlt-firmware dsp/asm/drm_kern.s (same owner,
// GPL-3.0-or-later), the firmware's original SISD drum kernels that sound_dsp::drm replaces
// bit for bit (tests/drm.rs). Do not edit; the firmware uses the sound-dsp kernels now.
// One change since: I12/I13 are loaded through R12, not through I13 (same-DAG rule, PGR 6-15).
// SPDX-License-Identifier: GPL-3.0-or-later
// Drum and click voice kernels (lib/drm_kern.h). sharc-cc ABI (open-sharc-toolchain
// docs/abi.md): argument pointer in R4; R0-R2, R4, R8, R12, I4, I12, I13, M4, M12 are scratch;
// the other data registers used are saved below the frame and restored. Every kernel is a
// plain SISD loop (PGR ch. 4 compute and conditional instructions, LCNTR/DO UNTIL LCE loops);
// the operation order matches lib/drm_kern.c so the host reference rounds alike.

.section .text;

// Saves R3, R5-R7, R9-R11, R13-R15 at DM(-2..-11, I6).
#define SAVE \
    DM(I7, M7) = R3;  DM(I7, M7) = R5;  DM(I7, M7) = R6;  DM(I7, M7) = R7; \
    DM(I7, M7) = R9;  DM(I7, M7) = R10; DM(I7, M7) = R11; DM(I7, M7) = R13; \
    DM(I7, M7) = R14; DM(I7, M7) = R15

#define RESTORE_RET \
    R3 = DM(-2, I6);  R5 = DM(-3, I6);  R6 = DM(-4, I6);  R7 = DM(-5, I6); \
    R9 = DM(-6, I6);  R10 = DM(-7, I6); R11 = DM(-8, I6); R13 = DM(-9, I6); \
    R14 = DM(-10, I6); R15 = DM(-11, I6); \
    I12 = DM(-1, I6); \
    JUMP (M14, I12) (DB); \
    NOP; \
    RFRAME

// ---- dk_osc(dk_osc_a *a): {out, n, ph, inc, ib, penv, pdec, amp, adec, gain} ----
.global _dk_osc;
_dk_osc:
    SAVE;
    I13 = R4;
    I4 = PM(0, I13);          // out
    R2 = PM(1, I13);          // n
    R0 = PM(2, I13);          // ph
    R1 = PM(3, I13);          // inc
    R12 = PM(4, I13);         // ib
    R3 = PM(5, I13);          // penv
    R5 = PM(6, I13);          // pdec
    R6 = PM(7, I13);          // amp
    R7 = PM(8, I13);          // adec
    R9 = PM(9, I13);          // gain
    R10 = 0x3F800000;         // 1.0
    R11 = 0x40800000;         // 4.0
    R13 = 0x40000000;         // 2.0
    R14 = 0x3FC00000;         // 1.5
    R15 = 0x3F000000;         // 0.5
    R2 = PASS R2;
    IF EQ JUMP .Losc_done;
    LCNTR = R2, DO .Losc_end UNTIL LCE;
        F8 = F12 * F3;        // ib * penv
        F8 = F8 + F1;         // + inc
        F0 = F0 + F8;         // ph += f
        COMP(F0, F10);
        IF GE F0 = F0 - F10;  // wrap
        F3 = F3 * F5;         // penv *= pdec
        F8 = F0 * F11;        // 4 ph
        F8 = F8 - F10;        // u = 4 ph - 1
        COMP(F8, F10);
        IF GT F8 = F13 - F8;  // u > 1: 2 - u
        F4 = F8 * F8;
        F4 = F4 * F15;
        F4 = F14 - F4;        // 1.5 - 0.5 u^2
        F8 = F8 * F4;         // s
        F8 = F8 * F6;         // * amp
        F8 = F8 * F9;         // * gain
        F4 = DM(0, I4);
        F4 = F4 + F8;
        DM(I4, M6) = F4;
.Losc_end:
        F6 = F6 * F7;         // amp *= adec
.Losc_done:
    PM(2, I13) = R0;
    PM(5, I13) = R3;
    PM(7, I13) = R6;
    RESTORE_RET;

// ---- dk_noise(dk_noise_a *a): {out, n, rng*, env, dec, gain} ----
.global _dk_noise;
_dk_noise:
    SAVE;
    I13 = R4;
    I4 = PM(0, I13);          // out
    R2 = PM(1, I13);          // n
    R12 = PM(2, I13);         // rng pointer
    I12 = R12;
    R3 = PM(3, I13);          // env
    R5 = PM(4, I13);          // dec
    R6 = PM(5, I13);          // gain
    R7 = 0x30000000;          // 2^-31
    R0 = PM(0, I12);          // rng state
    R2 = PASS R2;
    IF EQ JUMP .Lnz_done;
    LCNTR = R2, DO .Lnz_end UNTIL LCE;
        R1 = LSHIFT R0 BY 13;
        R0 = R0 XOR R1;
        R1 = LSHIFT R0 BY -17;
        R0 = R0 XOR R1;
        R1 = LSHIFT R0 BY 5;
        R0 = R0 XOR R1;
        F8 = FLOAT R0;
        F8 = F8 * F7;
        F8 = F8 * F3;         // * env
        F8 = F8 * F6;         // * gain
        F4 = DM(0, I4);
        F4 = F4 + F8;
        DM(I4, M6) = F4;
.Lnz_end:
        F3 = F3 * F5;         // env *= dec
.Lnz_done:
    PM(0, I12) = R0;
    PM(3, I13) = R3;
    RESTORE_RET;

// ---- dk_envmix(dk_env_a *a): {src, out, n, env, dec, gain} ----
.global _dk_envmix;
_dk_envmix:
    SAVE;
    I13 = R4;
    R12 = PM(0, I13);         // src
    I12 = R12;
    I4 = PM(1, I13);          // out
    R2 = PM(2, I13);          // n
    R3 = PM(3, I13);          // env
    R5 = PM(4, I13);          // dec
    R6 = PM(5, I13);          // gain
    R2 = PASS R2;
    IF EQ JUMP .Lem_done;
    LCNTR = R2, DO .Lem_end UNTIL LCE;
        F8 = PM(I12, M14);
        F8 = F8 * F3;
        F8 = F8 * F6;
        F4 = DM(0, I4);
        F4 = F4 + F8;
        DM(I4, M6) = F4;
.Lem_end:
        F3 = F3 * F5;
.Lem_done:
    PM(3, I13) = R3;
    RESTORE_RET;

// ---- dk_bq(dk_bq_a *a): {biquad *f, x, y, n}; biquad = {b0, b1, b2, a1, a2, z1, z2} ----
.global _dk_bq;
_dk_bq:
    SAVE;
    I13 = R4;
    I4 = PM(1, I13);          // x
    R12 = PM(2, I13);         // y
    I12 = R12;
    R2 = PM(3, I13);          // n
    R12 = PM(0, I13);         // f
    I13 = R12;
    R3 = PM(0, I13);          // b0
    R5 = PM(1, I13);          // b1
    R6 = PM(2, I13);          // b2
    R7 = PM(3, I13);          // a1
    R9 = PM(4, I13);          // a2
    R10 = PM(5, I13);         // z1
    R11 = PM(6, I13);         // z2
    R2 = PASS R2;
    IF EQ JUMP .Lbq_done;
    LCNTR = R2, DO .Lbq_end UNTIL LCE;
        F0 = DM(I4, M6);      // x
        F1 = F3 * F0;
        F1 = F1 + F10;        // y = b0 x + z1
        F10 = F5 * F0;
        F8 = F7 * F1;
        F10 = F10 - F8;
        F10 = F10 + F11;      // z1 = b1 x - a1 y + z2
        F11 = F6 * F0;
        F8 = F9 * F1;
        F11 = F11 - F8;       // z2 = b2 x - a2 y
.Lbq_end:
        PM(I12, M14) = F1;
.Lbq_done:
    PM(5, I13) = R10;
    PM(6, I13) = R11;
    RESTORE_RET;

// ---- dk_squares(dk_sq_a *a): {out, n, ph*, inc*, k, scale} ----
.global _dk_squares;
_dk_squares:
    SAVE;
    I13 = R4;
    R15 = PM(0, I13);         // out pointer (restarted for each oscillator)
    R2 = PM(1, I13);          // n
    R12 = PM(2, I13);         // ph pointer
    I12 = R12;
    R14 = PM(4, I13);         // k
    R6 = PM(5, I13);          // scale
    R12 = PM(3, I13);         // inc pointer
    I13 = R12;
    F7 = -F6;                 // -scale
    R10 = 0x3F800000;         // 1.0
    R11 = 0x3F000000;         // 0.5
    R2 = PASS R2;
    IF EQ JUMP .Lsq_done;
.Lsq_osc:
    R14 = PASS R14;
    IF EQ JUMP .Lsq_done;
    I4 = R15;
    R0 = PM(0, I12);          // ph
    R1 = PM(I13, M14);        // inc, advance
    LCNTR = R2, DO .Lsq_end UNTIL LCE;
        F0 = F0 + F1;
        COMP(F0, F10);
        IF GE F0 = F0 - F10;
        // one conditional only: a conditional compute rewrites the ALU flags
        F8 = PASS F7;             // -scale
        COMP(F0, F11);
        IF LT F8 = PASS F6;       // ph < 0.5: +scale
        F4 = DM(0, I4);
        F4 = F4 + F8;
.Lsq_end:
        DM(I4, M6) = F4;
    PM(I12, M14) = R0;        // store ph, advance
    R14 = R14 - 1;
    JUMP .Lsq_osc;
.Lsq_done:
    RESTORE_RET;

// ---- dk_pan(dk_pan_a *a): {src, L, R, n, gl, gr} ----
.global _dk_pan;
_dk_pan:
    SAVE;
    I13 = R4;
    R12 = PM(0, I13);         // src
    I12 = R12;
    I4 = PM(1, I13);          // L
    R13 = PM(2, I13);         // R pointer
    R2 = PM(3, I13);          // n
    R3 = PM(4, I13);          // gl
    R5 = PM(5, I13);          // gr
    I13 = R13;
    R2 = PASS R2;
    IF EQ JUMP .Lpan_done;
    LCNTR = R2, DO .Lpan_end UNTIL LCE;
        F0 = PM(I12, M14);
        F1 = F0 * F3;
        F4 = DM(0, I4);
        F4 = F4 + F1;
        DM(I4, M6) = F4;
        F1 = F0 * F5;
        F4 = PM(0, I13);
        F4 = F4 + F1;
.Lpan_end:
        PM(I13, M14) = F4;
.Lpan_done:
    RESTORE_RET;

// ---- dk_zero(float *p, uint32_t n): p in R4, n in R8 ----
.global _dk_zero;
_dk_zero:
    I4 = R4;
    R0 = 0;
    R8 = PASS R8;
    IF EQ JUMP .Lz_done;
    LCNTR = R8, DO .Lz_end UNTIL LCE;
        NOP;
.Lz_end:
        DM(I4, M6) = R0;
.Lz_done:
    I12 = DM(-1, I6);
    JUMP (M14, I12) (DB);
    NOP;
    RFRAME;
