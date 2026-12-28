// Kick drum voice (sound_ref::fx::Kick): sine by a rotation whose angle w falls exponentially
// (cos w ~ 1 - w^2/2, sin w ~ w - w^3/6), exponential amplitude decay, noise click from a
// 32-bit Galois LFSR (taps 0xA3000000). Output = voice x input.
// void kick_process(state *s, const float *in, float *out, int n)
// state: [0] c [1] s [2] w [3] w_end [4] kw [5] amp [6] ka [7] click [8] kc [9] LFSR (int)
    .section .text;
    .global _kick_process;
_kick_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F8 = DM(0, I4);
    F9 = DM(1, I4);
    F10 = DM(2, I4);
    F11 = DM(3, I4);
    F12 = DM(4, I4);
    F13 = DM(5, I4);
    F14 = DM(6, I4);
    F15 = DM(7, I4);
    R7 = DM(9, I4);
    LCNTR = R0, DO .Lkk UNTIL LCE;
    R1 = 1;
    R1 = R7 AND R1;
    R7 = LSHIFT R7 BY -1;
    R2 = 0xA3000000;
    IF NE R7 = R7 XOR R2;      // flags from the AND
    R2 = -31;
    F1 = FLOAT R7 BY R2;       // noise in [-1, 1)
    F2 = F13 * F9;             // amp s
    F3 = F15 * F1;             // click noise
    F2 = F2 + F3;              // y
    F3 = F10 * F10;            // w2
    R4 = 0x3F000000;
    F4 = F4 * F3;
    R5 = 0x3F800000;
    F4 = F5 - F4;              // cw = 1 - w2/2
    R5 = 0x3E2AAAAB;           // 0.16666667
    F5 = F5 * F3;
    F5 = F5 * F10;
    F5 = F10 - F5;             // sw = w - w2 w / 6
    F0 = F8 * F4;
    F1 = F9 * F5;
    F0 = F0 - F1;              // c'
    F1 = F9 * F4;
    F3 = F8 * F5;
    F9 = F1 + F3;              // s'
    F8 = PASS F0;
    F0 = F11 - F10;
    F0 = F12 * F0;
    F10 = F10 + F0;            // w towards w_end
    F13 = F13 * F14;           // amp decay
    F0 = DM(8, I4);
    F15 = F15 * F0;            // click decay
    F0 = DM(I1, M6);
    F2 = F0 * F2;
.Lkk:
    DM(I2, M6) = F2;
    DM(0, I4) = F8;
    DM(1, I4) = F9;
    DM(2, I4) = F10;
    DM(5, I4) = F13;
    DM(7, I4) = F15;
    DM(9, I4) = R7;
    LEAVE;
