// Huovilainen ladder filter as in sst-filters VintageLadders.h "Huov" (Surge Synth Team,
// GPL-3.0-or-later; docs/third-party.md), sound_ref::port::Ladder: two passes per sample,
// five clamped [7/6] Pade tanh per pass, division by RECIPS + two Newton steps.
// void ladder_process(state *s, const float *in, float *out, int n)
// state: [0] tune [1] resquad [2] gcomp [3..8] delay0..5 [9..11] stageTanh0..2
    .section .text;
    .global _ladder_process;
_ladder_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F6 = DM(0, I4);
    F5 = DM(1, I4);
    F8 = DM(3, I4);  F9 = DM(4, I4);  F10 = DM(5, I4);
    F11 = DM(6, I4); F12 = DM(7, I4); F13 = DM(8, I4);
    F14 = DM(9, I4); F15 = DM(10, I4); F7 = DM(11, I4);
    LCNTR = R0, DO .Lld UNTIL LCE;
    LCNTR = 2, DO .Lpass UNTIL LCE;
    // input = x - resquad (d5 - gcomp x)
    F1 = DM(0, I1);
    F2 = DM(2, I4);
    F2 = F2 * F1;
    F2 = F13 - F2;
    F2 = F5 * F2;
    F0 = F1 - F2;
    F1 = 0.014285714;          // 1/70
    F0 = F0 * F1;
    CALL .Ltanh;
    F0 = F0 - F14;
    F0 = F6 * F0;
    F8 = F8 + F0;              // stage0 = delay0
    // k = 1
    F1 = 0.014285714;
    F0 = F8 * F1;
    CALL .Ltanh;
    F14 = PASS F0;             // stageTanh0
    F0 = F14 - F15;
    F0 = F6 * F0;
    F9 = F9 + F0;              // stage1
    // k = 2
    F1 = 0.014285714;
    F0 = F9 * F1;
    CALL .Ltanh;
    F15 = PASS F0;             // stageTanh1
    F0 = F15 - F7;
    F0 = F6 * F0;
    F10 = F10 + F0;            // stage2
    // k = 3
    F1 = 0.014285714;
    F0 = F10 * F1;
    CALL .Ltanh;
    F7 = PASS F0;              // stageTanh2
    F1 = 0.014285714;
    F0 = F11 * F1;
    CALL .Ltanh;
    F0 = F7 - F0;
    F0 = F6 * F0;
    F11 = F11 + F0;            // stage3
    F0 = F11 + F12;
    F1 = 0.5;
    F13 = F1 * F0;             // delay5
.Lpass:
    F12 = PASS F11;            // delay4
    MODIFY(I1, 1);
.Lld:
    DM(I2, M6) = F13;
    DM(3, I4) = F8;  DM(4, I4) = F9;  DM(5, I4) = F10;
    DM(6, I4) = F11; DM(7, I4) = F12; DM(8, I4) = F13;
    DM(9, I4) = F14; DM(10, I4) = F15; DM(11, I4) = F7;
    LEAVE;
// F0 = fasttanh_clamped(F0); uses F1-F4
.Ltanh:
    F1 = 5.0;
    F0 = CLIP F0 BY F1;
    F1 = F0 * F0;              // x2
    F3 = 378.0;
    F2 = F3 + F1;
    F2 = F1 * F2;
    F3 = 17325.0;
    F2 = F3 + F2;
    F2 = F1 * F2;
    F3 = 135135.0;
    F2 = F3 + F2;
    F2 = F0 * F2;              // num
    F3 = 28.0;
    F3 = F3 * F1;
    F4 = 3150.0;
    F3 = F4 + F3;
    F3 = F1 * F3;
    F4 = 62370.0;
    F3 = F4 + F3;
    F3 = F1 * F3;
    F4 = 135135.0;
    F3 = F4 + F3;              // den
    F4 = RECIPS F3;
    F1 = F3 * F4;
    F0 = 2.0;
    F1 = F0 - F1;
    F4 = F4 * F1;
    F1 = F3 * F4;
    F1 = F0 - F1;
    RTS (DB);
    F4 = F4 * F1;
    F0 = F2 * F4;
