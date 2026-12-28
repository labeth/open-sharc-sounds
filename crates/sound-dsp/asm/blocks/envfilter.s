// Envelope filter (sound_ref::fx::EnvFilter): envelope follower drives the SVF g; the
// coefficients come from RECIPS and two Newton steps every sample.
// void envfilter_process(state *s, const float *in, float *out, int n)
// state: [0] env [1] attack k [2] release k [3] g0 [4] depth [5] gmax [6] k (1/Q) [7] gain
//        [8] ic1 [9] ic2
    .section .text;
    .global _envfilter_process;
_envfilter_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F9 = DM(0, I4);
    F10 = DM(1, I4);
    F11 = DM(2, I4);
    F14 = DM(8, I4);
    F15 = DM(9, I4);
    LCNTR = R0, DO .Lef UNTIL LCE;
    F8 = DM(I1, M6);           // v0
    F1 = ABS F8;
    F2 = PASS F11;
    COMP(F1, F9);
    IF GT F2 = PASS F10;
    F3 = F1 - F9;
    F3 = F2 * F3;
    F9 = F9 + F3;              // envelope
    F0 = DM(4, I4);
    F0 = F0 * F9;
    F1 = DM(3, I4);
    F0 = F1 + F0;
    F1 = DM(5, I4);
    F0 = MIN(F0, F1);          // g
    F1 = DM(6, I4);
    F1 = F0 + F1;
    F1 = F0 * F1;
    F2 = 1.0;
    F1 = F2 + F1;              // 1 + g (g + k)
    F2 = RECIPS F1;
    F3 = F1 * F2;
    F4 = 2.0;
    F3 = F4 - F3;
    F2 = F2 * F3;
    F3 = F1 * F2;
    F3 = F4 - F3;
    F2 = F2 * F3;              // a1
    F3 = F0 * F2;              // a2
    F4 = F0 * F3;              // a3
    F5 = F8 - F15;             // v3
    F6 = F2 * F14;
    F7 = F3 * F5;
    F6 = F6 + F7;              // v1
    F7 = F3 * F14;
    F7 = F15 + F7;
    F5 = F4 * F5;
    F7 = F7 + F5;              // v2
    F5 = F6 + F6;
    F14 = F5 - F14;
    F5 = F7 + F7;
    F15 = F5 - F15;
    F5 = DM(7, I4);
    F5 = F5 * F6;
.Lef:
    DM(I2, M6) = F5;
    DM(0, I4) = F9;
    DM(8, I4) = F14;
    DM(9, I4) = F15;
    LEAVE;
