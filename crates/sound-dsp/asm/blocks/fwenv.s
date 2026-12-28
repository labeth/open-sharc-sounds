// Envelope filter of the firmware engine (open-helixlt-firmware dsp/blocks/envfilter.c,
// `ef_proc`), sound_ref::fw::EnvFilter, on the engine's state struct: envelope over each
// sub-block of 8, cutoff base 2^(+-range min(1, gain env)), SVF redesign (dm_exp2, dm_tan
// as dmath.c computes them; divisions by RECIPS + two Newton steps), then the SVF.
// void fwenv_process(ef_st *s, const float *in, float *out, int n), n a multiple of 8
// ef_st words: [0] g [1] k [2] a1 [3] a2 [4] a3 [5] ic1 [6] ic2 [7..9] env att rel y
// [10] gain [11] base [12] range [13] q [14] mix [15] att [16] rel [17] mode [18] down
// [19] last_hz
    .section .text;
    .global _fwenv_process;
_fwenv_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I0 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    R0 = LSHIFT R0 BY -3;
    M0 = R0;                   // sub-blocks of 8 (R0 is F0 below)
    // fx_mix: dry F13, wet F14 (from mix, clamped to 0..1)
    F0 = DM(14, I4);
    R1 = R1 - R1;
    F0 = MAX(F0, F1);
    F1 = 1.0;
    F0 = MIN(F0, F1);
    F13 = F1 - F0;
    F13 = F13 + F13;
    F2 = 0.5;
    COMP(F0, F2);
    IF LT F13 = PASS F1;
    F14 = F0 + F0;
    COMP(F0, F2);
    IF GT F14 = PASS F1;
    // mode weights: F10 low-pass, F11 band-pass, F12 high-pass
    R10 = R10 - R10; R11 = R11 - R11; R12 = R12 - R12;
    R3 = DM(17, I4);
    R3 = PASS R3;
    IF EQ F10 = PASS F1;
    R4 = 1;
    COMP(R3, R4);
    IF EQ F11 = PASS F1;
    COMP(R3, R4);
    IF GT F12 = PASS F1;
    F8 = DM(5, I4);            // ic1
    F9 = DM(6, I4);            // ic2
    F15 = DM(9, I4);           // envelope
    LCNTR = M0, DO .Lfe_sub UNTIL LCE;
    // envelope over 8 samples
    F5 = DM(7, I4);
    F6 = DM(8, I4);
    LCNTR = 8, DO .Lfe_env UNTIL LCE;
    F1 = DM(I1, M6);
    F1 = ABS F1;
    F2 = PASS F6;
    COMP(F1, F15);
    IF GT F2 = PASS F5;
    F1 = F1 - F15;
    F1 = F2 * F1;
.Lfe_env:
    F15 = F15 + F1;
    // c = min(1, gain env); hz = base exp2(+-range c)
    F1 = DM(10, I4);
    F1 = F1 * F15;
    F2 = 1.0;
    F1 = MIN(F1, F2);
    F2 = DM(12, I4);
    R3 = DM(18, I4);
    R3 = PASS R3;
    IF NE F2 = -F2;
    F0 = F2 * F1;
    CALL .Lexp2;
    F2 = DM(11, I4);
    F0 = F2 * F0;              // hz
    F5 = PASS F0;
    // svf_design: clamp, g = tan(pi hz / fs), k = 1/q, a1..a3
    DM(19, I4) = F5;           // last_hz
    F1 = 5.0;
    F0 = MAX(F0, F1);
    F1 = 21600.0;
    F0 = MIN(F0, F1);
    F1 = 3.14159265358979;
    F0 = F1 * F0;
    F1 = 48000.0;
    CALL .Ldiv;                // F0 = F0 / F1
    F7 = PASS F0;              // x
    F1 = 1.57079633;
    F0 = F7 + F1;
    CALL .Lsin;                // cos x
    F4 = PASS F0;
    F2 = ABS F4;
    F3 = 1e-9;
    COMP(F2, F3);
    IF LT F4 = PASS F3;
    F0 = PASS F7;
    CALL .Lsin;                // sin x
    F1 = PASS F4;
    CALL .Ldiv;                // g
    DM(0, I4) = F0;
    F7 = PASS F0;
    F1 = DM(13, I4);
    F2 = 0.5;
    F1 = MAX(F1, F2);
    F0 = 1.0;
    CALL .Ldiv;                // k = 1 / q
    DM(1, I4) = F0;
    F0 = F7 + F0;
    F0 = F7 * F0;
    F1 = 1.0;
    F1 = F1 + F0;
    F0 = 1.0;
    CALL .Ldiv;                // a1
    F4 = PASS F0;
    F5 = F7 * F4;              // a2
    F6 = F7 * F5;              // a3
    F3 = DM(1, I4);            // k
    // 8 samples of SVF
    LCNTR = 8, DO .Lfe_svf UNTIL LCE;
    F0 = DM(I0, M6);           // x
    F1 = F0 - F9;              // v3
    F2 = F4 * F8;
    F7 = F5 * F1;
    F2 = F2 + F7;              // v1
    F7 = F5 * F8;
    F7 = F9 + F7;
    F1 = F6 * F1;
    F7 = F7 + F1;              // v2
    F1 = F2 + F2;
    F8 = F1 - F8;
    F1 = F7 + F7;
    F9 = F1 - F9;
    F1 = F3 * F2;
    F1 = F0 - F1;
    F1 = F1 - F7;              // hp
    F1 = F12 * F1;
    F2 = F11 * F2;
    F1 = F2 + F1;
    F7 = F10 * F7;
    F1 = F7 + F1;              // y
    F0 = F13 * F0;
    F1 = F14 * F1;
    F0 = F0 + F1;
.Lfe_svf:
    DM(I2, M6) = F0;
.Lfe_sub:
    NOP;
    DM(2, I4) = F4;
    DM(3, I4) = F5;
    DM(4, I4) = F6;
    DM(5, I4) = F8;
    DM(6, I4) = F9;
    DM(9, I4) = F15;
    LEAVE;
// F0 = F0 / F1 (RECIPS + two Newton steps); uses F2, F3, F4 (free at every call)
.Ldiv:
    F2 = RECIPS F1;
    F4 = 2.0;
    F3 = F1 * F2;
    F3 = F4 - F3;
    F2 = F2 * F3;
    F3 = F1 * F2;
    F3 = F4 - F3;
    RTS (DB);                  // two delay slots
    F2 = F2 * F3;
    F0 = F0 * F2;
// F0 = dm_exp2(F0) for |F0| < 126; uses R3, F1, F2 (R3 is the exponent: F1 holds the polynomial)
.Lexp2:
    R3 = TRUNC F0;
    F2 = FLOAT R3;
    COMP(F2, F0);
    IF GT R3 = R3 - 1;
    F2 = FLOAT R3;
    F0 = F0 - F2;              // f
    F1 = 0.000154035304;
    F1 = F1 * F0;
    F2 = 0.00133335581;
    F1 = F2 + F1;
    F1 = F1 * F0;
    F2 = 0.00961812911;
    F1 = F2 + F1;
    F1 = F1 * F0;
    F2 = 0.0555041087;
    F1 = F2 + F1;
    F1 = F1 * F0;
    F2 = 0.240226507;
    F1 = F2 + F1;
    F1 = F1 * F0;
    F2 = 0.693147181;
    F1 = F2 + F1;
    F1 = F1 * F0;
    F2 = 1.0;
    RTS (DB);
    F1 = F2 + F1;
    F0 = SCALB F1 BY R3;
// F0 = dm_sin(F0); uses R5, F1-F3
.Lsin:
    F1 = 0.159154943;
    F1 = F1 * F0;
    F2 = 0.5;
    F1 = F1 + F2;
    R5 = TRUNC F1;
    F2 = FLOAT R5;
    COMP(F2, F1);
    IF GT R5 = R5 - 1;
    F2 = FLOAT R5;             // k
    F1 = 6.28318530717959;
    F2 = F2 * F1;
    F0 = F0 - F2;
    F1 = 1.57079633;
    COMP(F0, F1);
    F2 = 3.14159265358979;
    IF GT F0 = F2 - F0;
    F1 = -1.57079633;
    COMP(F0, F1);
    F2 = -3.14159265358979;
    IF LT F0 = F2 - F0;
    F1 = F0 * F0;              // x2
    F2 = -2.50521084e-8;
    F2 = F2 * F1;
    F3 = 2.75573192e-6;
    F2 = F3 + F2;
    F2 = F2 * F1;
    F3 = -0.000198412698;
    F2 = F3 + F2;
    F2 = F2 * F1;
    F3 = 0.00833333333;
    F2 = F3 + F2;
    F2 = F2 * F1;
    F3 = -0.166666667;
    F2 = F3 + F2;
    F2 = F2 * F1;
    F3 = 1.0;
    RTS (DB);
    F2 = F3 + F2;
    F0 = F0 * F2;
