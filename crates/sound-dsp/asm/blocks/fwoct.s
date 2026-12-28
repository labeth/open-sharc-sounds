// Octaver of the firmware engine (open-helixlt-firmware dsp/blocks/octaver.c, `oct_proc`),
// sound_ref::fw::Octaver: works on the engine's own state struct, so it can replace the C loop.
// void fwoct_process(oct_st *s, const float *in, float *out, int n)
// oct_st words: [0..6] track biquad b0 b1 b2 a1 a2 z1 z2 [7..13] tone biquad [14..16] env
// att rel y [17..19] tenv [20..22] dc r x1 y1 [23] hi [24] ff1 [25] ff2 [26] dry [27] sub1
// [28] sub2 [29] up
    .section .text;
    .global _fwoct_process;
_fwoct_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F8 = DM(5, I4);  F9 = DM(6, I4);
    F10 = DM(12, I4); F11 = DM(13, I4);
    F12 = DM(16, I4); F13 = DM(19, I4);
    F14 = DM(21, I4); F15 = DM(22, I4);
    R5 = DM(23, I4); R6 = DM(24, I4); R7 = DM(25, I4);
    LCNTR = R0, DO .Lfo UNTIL LCE;
    F0 = DM(I1, M6);           // x
    // e = env_tick(env, x)
    F1 = ABS F0;
    F2 = DM(15, I4);
    F3 = DM(14, I4);
    COMP(F1, F12);
    IF GT F2 = PASS F3;
    F1 = F1 - F12;
    F1 = F2 * F1;
    F12 = F12 + F1;
    // xt = bq_tick(track, x)
    F2 = DM(0, I4);
    F1 = F2 * F0;
    F1 = F1 + F8;              // xt
    F2 = DM(1, I4);
    F2 = F2 * F0;
    F3 = DM(3, I4);
    F3 = F3 * F1;
    F2 = F2 - F3;
    F8 = F2 + F9;
    F2 = DM(2, I4);
    F2 = F2 * F0;
    F3 = DM(4, I4);
    F3 = F3 * F1;
    F9 = F2 - F3;
    // te = env_tick(tenv, xt)
    F2 = ABS F1;
    F3 = DM(18, I4);
    F4 = DM(17, I4);
    COMP(F2, F13);
    IF GT F3 = PASS F4;
    F2 = F2 - F13;
    F2 = F3 * F2;
    F13 = F13 + F2;
    // hysteresis and the Schmitt trigger / flip-flops
    F2 = 0.1;
    F2 = F2 * F13;
    F3 = 1e-5;
    F2 = F2 + F3;              // hyst
    R5 = PASS R5;
    IF NE JUMP .Lfo_hi;
    COMP(F1, F2);
    IF LE JUMP .Lfo_ff;
    R5 = 1;
    R3 = 1;
    R6 = R6 XOR R3;
    IF NE R7 = R7 XOR R3;      // flags of the XOR: ff1 now set
    JUMP .Lfo_ff;
.Lfo_hi:
    F3 = -F2;
    COMP(F1, F3);
    IF LT R5 = R5 - R5;
.Lfo_ff:
    // dc = dc_tick(dc, |xt|)
    F2 = ABS F1;
    F3 = F2 - F14;
    F4 = DM(20, I4);
    F4 = F4 * F15;
    F3 = F3 + F4;
    F14 = PASS F2;
    F15 = PASS F3;
    // v = sub1 (+-e) + sub2 (+-e) + up 2 dc
    F2 = PASS F12;
    R6 = PASS R6;
    IF EQ F2 = -F2;
    F4 = DM(27, I4);
    F2 = F4 * F2;
    F4 = PASS F12;
    R7 = PASS R7;
    IF EQ F4 = -F4;
    F1 = DM(28, I4);
    F4 = F1 * F4;
    F2 = F2 + F4;
    F4 = DM(29, I4);
    F4 = F4 + F4;
    F4 = F4 * F3;
    F2 = F2 + F4;              // v
    // tone biquad
    F3 = DM(7, I4);
    F1 = F3 * F2;
    F1 = F1 + F10;             // y
    F3 = DM(8, I4);
    F3 = F3 * F2;
    F4 = DM(10, I4);
    F4 = F4 * F1;
    F3 = F3 - F4;
    F10 = F3 + F11;
    F3 = DM(9, I4);
    F3 = F3 * F2;
    F4 = DM(11, I4);
    F4 = F4 * F1;
    F11 = F3 - F4;
    F3 = DM(26, I4);
    F3 = F3 * F0;
    F3 = F3 + F1;
.Lfo:
    DM(I2, M6) = F3;
    // denormal flush of the biquad states (as the engine does after each block)
    F4 = 1e-20;
    F2 = ABS F10; COMP(F2, F4); IF LT F10 = F10 - F10;
    F2 = ABS F11; COMP(F2, F4); IF LT F11 = F11 - F11;
    F2 = ABS F8;  COMP(F2, F4); IF LT F8 = F8 - F8;
    F2 = ABS F9;  COMP(F2, F4); IF LT F9 = F9 - F9;
    DM(5, I4) = F8;  DM(6, I4) = F9;
    DM(12, I4) = F10; DM(13, I4) = F11;
    DM(16, I4) = F12; DM(19, I4) = F13;
    DM(21, I4) = F14; DM(22, I4) = F15;
    DM(23, I4) = R5; DM(24, I4) = R6; DM(25, I4) = R7;
    LEAVE;
