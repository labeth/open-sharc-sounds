// Snare voice (sound_ref::fx::Snare): two decaying sine modes (quadrature oscillators) plus
// LFSR noise through a band-pass SVF. Output = voice x input.
// void snare_process(state *s, const float *in, float *out, int n)
// state: [0..3] mode 1 c s cw sw [4..7] mode 2 [8] am [9] km [10] an [11] kn
//        [12] a1 [13] a2 [14] a3 [15] ic1 [16] ic2 [17] LFSR (int)
    .section .text;
    .global _snare_process;
_snare_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R3 = DM(1, I6);
    F14 = DM(15, I4);
    F15 = DM(16, I4);
    R7 = DM(17, I4);
    LCNTR = R3, DO .Lsn UNTIL LCE;
    // modes: t = s1 + s2, rotate both
    F4 = DM(0, I4);  F5 = DM(1, I4);  F6 = DM(2, I4);  F13 = DM(3, I4);
    F0 = F4 * F6;
    F1 = F5 * F13;
    F0 = F0 - F1;
    F1 = F5 * F6;
    F2 = F4 * F13;
    F1 = F1 + F2;
    DM(0, I4) = F0;
    DM(1, I4) = F1;
    F3 = PASS F5;              // s1
    F4 = DM(4, I4);  F5 = DM(5, I4);  F6 = DM(6, I4);  F13 = DM(7, I4);
    F0 = F4 * F6;
    F1 = F5 * F13;
    F0 = F0 - F1;
    F1 = F5 * F6;
    F2 = F4 * F13;
    F1 = F1 + F2;
    DM(4, I4) = F0;
    DM(5, I4) = F1;
    F3 = F3 + F5;              // t
    R1 = 1;
    R1 = R7 AND R1;
    R7 = LSHIFT R7 BY -1;
    R2 = 0xA3000000;
    IF NE R7 = R7 XOR R2;
    R2 = -31;
    F8 = FLOAT R7 BY R2;       // noise v0
    F9 = F8 - F15;
    F0 = DM(12, I4);
    F10 = F0 * F14;
    F0 = DM(13, I4);
    F11 = F0 * F9;
    F10 = F10 + F11;           // v1
    F11 = F0 * F14;
    F11 = F15 + F11;
    F0 = DM(14, I4);
    F12 = F0 * F9;
    F11 = F11 + F12;           // v2
    F12 = F10 + F10;
    F14 = F12 - F14;
    F12 = F11 + F11;
    F15 = F12 - F15;
    F0 = DM(8, I4);            // am
    F1 = DM(10, I4);           // an
    F2 = F0 * F3;
    F4 = F1 * F10;
    F2 = F2 + F4;              // y
    F4 = DM(9, I4);
    F0 = F0 * F4;
    DM(8, I4) = F0;
    F4 = DM(11, I4);
    F1 = F1 * F4;
    DM(10, I4) = F1;
    F0 = DM(I1, M6);
    F2 = F0 * F2;
.Lsn:
    DM(I2, M6) = F2;
    DM(15, I4) = F14;
    DM(16, I4) = F15;
    DM(17, I4) = R7;
    LEAVE;
