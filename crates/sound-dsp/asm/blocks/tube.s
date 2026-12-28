// Tube preamp stage after Guitarix tubestageF (GPL-2.0-or-later; docs/third-party.md),
// sound_ref::port::TubeStage: anti-alias biquad + one-pole, Koren 12AX7 table with cathode
// feedback (low-passed), divider, one-pole DC-blocking high-pass.
// void tube_process(state *s, const float *in, float *out, int n)
// state: [0..4] biquad b0 b1 b2 a1 a2 [5,6] biquad z [7] aa1 [8] aa1k [9] Vk0
//        [10] VkC - V+ [11] feedback gain [12] feedback k [13] feedback state [14] previous
//        stage output [15] 1/divider [16] hp k [17] hp x1 [18] hp y1 [19] input gain
//        [20] table address (2001 points + 1 guard)
    .section .text;
    .global _tube_process;
_tube_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F12 = DM(5, I4);
    F13 = DM(6, I4);
    F14 = DM(7, I4);
    F15 = DM(13, I4);
    F11 = DM(14, I4);
    R10 = DM(20, I4);
    LCNTR = R0, DO .Ltb UNTIL LCE;
    F0 = DM(I1, M6);
    F1 = DM(19, I4);
    F0 = F1 * F0;              // v = gain x
    F1 = DM(0, I4);
    F1 = F1 * F0;
    F1 = F1 + F12;             // y
    F2 = DM(1, I4);
    F2 = F2 * F0;
    F2 = F2 + F13;
    F3 = DM(3, I4);
    F3 = F3 * F1;
    F12 = F2 - F3;
    F2 = DM(2, I4);
    F2 = F2 * F0;
    F3 = DM(4, I4);
    F3 = F3 * F1;
    F13 = F2 - F3;
    F2 = F1 - F14;
    F3 = DM(8, I4);
    F2 = F3 * F2;
    F14 = F14 + F2;            // aa1
    F2 = DM(11, I4);
    F2 = F11 * F2;
    F2 = F2 - F15;
    F3 = DM(12, I4);
    F2 = F3 * F2;
    F15 = F15 + F2;            // feedback state
    F0 = F14 + F15;
    F1 = DM(9, I4);
    F0 = F0 - F1;              // tube input
    F1 = 5.0;
    F0 = F0 + F1;
    F1 = 200.0;
    F0 = F0 * F1;              // table position
    R2 = R2 - R2;
    F0 = MAX(F0, F2);
    F1 = 2000.0;
    F0 = MIN(F0, F1);
    R1 = TRUNC F0;
    F2 = FLOAT R1;
    F3 = F0 - F2;              // fraction
    R4 = R1 + R10;
    I0 = R4;
    NOP;
    NOP;
    F4 = DM(I0, M6);
    F5 = DM(I0, M6);
    F5 = F5 - F4;
    F5 = F3 * F5;
    F4 = F4 + F5;
    F1 = DM(10, I4);
    F11 = F4 + F1;             // s
    F1 = DM(15, I4);
    F0 = F11 * F1;             // o
    F1 = DM(18, I4);
    F1 = F1 + F0;
    F2 = DM(17, I4);
    F1 = F1 - F2;
    F2 = DM(16, I4);
    F1 = F2 * F1;              // high-pass output
    DM(17, I4) = F0;
    DM(18, I4) = F1;
.Ltb:
    DM(I2, M6) = F1;
    DM(5, I4) = F12;
    DM(6, I4) = F13;
    DM(7, I4) = F14;
    DM(13, I4) = F15;
    DM(14, I4) = F11;
    LEAVE;
