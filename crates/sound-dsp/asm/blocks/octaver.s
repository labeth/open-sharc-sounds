// Sub-octave (sound_ref::fx::Octaver): flip-flop at rising zero crossings of the
// low-passed input, input x flip-flop low-passed and mixed in.
// void octaver_process(state *s, const float *in, float *out, int n)
// state: [0] detector [1] k1 [2] previous [3] flip-flop (+-1.0) [4] low-pass [5] k2 [6] dry
//        [7] sub
    .section .text;
    .global _octaver_process;
_octaver_process:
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
    R7 = R7 - R7;              // 0.0
    LCNTR = R0, DO .Loct UNTIL LCE;
    F1 = DM(I1, M6);
    F2 = F1 - F8;
    F2 = F9 * F2;
    F8 = F8 + F2;              // detector
    F3 = PASS F11;
    COMP(F10, F7);
    IF GT JUMP .Loct_nt;       // previous > 0: no rising crossing
    COMP(F8, F7);
    IF GT F11 = -F3;
.Loct_nt:
    F10 = PASS F8;
    F2 = F11 * F1;
    F2 = F2 - F12;
    F2 = F13 * F2;
    F12 = F12 + F2;            // low-pass
    F2 = F14 * F1;
    F3 = F15 * F12;
    F2 = F2 + F3;
.Loct:
    DM(I2, M6) = F2;
    DM(0, I4) = F8;
    DM(2, I4) = F10;
    DM(3, I4) = F11;
    DM(4, I4) = F12;
    LEAVE;
