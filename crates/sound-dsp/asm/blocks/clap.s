// Hand clap (sound_ref::fx::Clap): LFSR noise, band-pass SVF, retriggered bursts and tail.
// void clap_process(state *s, const float *in, float *out, int n)
// state: [0] a1 [1] a2 [2] a3 [3] ic1 [4] ic2 [5] amp [6] fast k [7] tail k [8] counter (int)
//        [9] bursts left (int) [10] period (int) [11] LFSR (int)
    .section .text;
    .global _clap_process;
_clap_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F14 = DM(3, I4);
    F15 = DM(4, I4);
    F6 = DM(5, I4);
    R3 = DM(8, I4);
    R4 = DM(9, I4);
    R5 = DM(10, I4);
    R7 = DM(11, I4);
    LCNTR = R0, DO .Lcl UNTIL LCE;
    R4 = PASS R4;
    IF EQ JUMP .Lcl_nb;
    R3 = PASS R3;
    IF NE JUMP .Lcl_dec;
    R6 = 0x3F800000;           // amp = 1.0
    R1 = 1;
    R4 = R4 - R1;
    R3 = PASS R5;
.Lcl_dec:
    R1 = 1;
    R3 = R3 - R1;
.Lcl_nb:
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
    F10 = F10 + F11;           // v1 (band-pass output)
    F11 = F0 * F14;
    F11 = F15 + F11;
    F0 = DM(2, I4);
    F12 = F0 * F9;
    F11 = F11 + F12;           // v2
    F12 = F10 + F10;
    F14 = F12 - F14;
    F12 = F11 + F11;
    F15 = F12 - F15;
    F0 = F6 * F10;             // y
    F13 = DM(6, I4);           // fast k
    F1 = DM(7, I4);            // tail k (R3/R4 hold the counters)
    R4 = PASS R4;
    IF NE F1 = PASS F13;
    F6 = F6 * F1;
    F1 = DM(I1, M6);
    F0 = F1 * F0;
.Lcl:
    DM(I2, M6) = F0;
    DM(3, I4) = F14;
    DM(4, I4) = F15;
    DM(5, I4) = F6;
    DM(8, I4) = R3;
    DM(9, I4) = R4;
    DM(11, I4) = R7;
    LEAVE;
