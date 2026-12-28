// Hi-hat voice (sound_ref::fx::Hat): LFSR noise through a high-pass SVF, exponential decay.
// void hat_process(state *s, const float *in, float *out, int n)
// state: [0] a1 [1] a2 [2] a3 [3] m0 [4] m1 [5] m2 [6] ic1 [7] ic2 [8] amp [9] k
//        [10] LFSR (int)
    .section .text;
    .global _hat_process;
_hat_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R3 = DM(1, I6);
    F14 = DM(6, I4);
    F15 = DM(7, I4);
    R7 = DM(10, I4);
    F13 = DM(8, I4);
    LCNTR = R3, DO .Lht UNTIL LCE;
    R1 = 1;
    R1 = R7 AND R1;
    R7 = LSHIFT R7 BY -1;
    R2 = 0xA3000000;
    IF NE R7 = R7 XOR R2;
    R2 = -31;
    F8 = FLOAT R7 BY R2;       // noise v0
    F9 = F8 - F15;
    F0 = DM(0, I4);
    F10 = F0 * F14;
    F0 = DM(1, I4);
    F11 = F0 * F9;
    F10 = F10 + F11;           // v1
    F11 = F0 * F14;
    F11 = F15 + F11;
    F0 = DM(2, I4);
    F12 = F0 * F9;
    F11 = F11 + F12;           // v2
    F12 = F10 + F10;
    F14 = F12 - F14;
    F12 = F11 + F11;
    F15 = F12 - F15;
    F0 = DM(3, I4);
    F12 = F0 * F8;             // m0 v0
    F0 = DM(4, I4);
    F1 = F0 * F10;
    F12 = F12 + F1;
    F0 = DM(5, I4);
    F1 = F0 * F11;
    F12 = F12 + F1;            // n
    F2 = F13 * F12;            // amp n
    F0 = DM(9, I4);
    F13 = F13 * F0;
    F0 = DM(I1, M6);
    F2 = F0 * F2;
.Lht:
    DM(I2, M6) = F2;
    DM(6, I4) = F14;
    DM(7, I4) = F15;
    DM(8, I4) = F13;
    DM(10, I4) = R7;
    LEAVE;
