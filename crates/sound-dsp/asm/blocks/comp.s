// Feed-forward compressor in the log domain (sound_ref::fx::Compressor): peak envelope,
// level 6.0206 log2(e) with log2 = LOGB exponent + polynomial of the SCALB mantissa,
// hard-knee gain, 2^x by biased TRUNC + polynomial + SCALB (PGR ch. 11 LOGB, SCALB, TRUNC).
// void comp_process(state *s, const float *in, float *out, int n)
// state: [0] envelope [1] attack k [2] release k [3] constant table (19 words, DM, read
//        in order every sample: 1e-6, 1, p4..p0, 6.0206, threshold, slope, make-up,
//        0.1660964, 126, 128, q4..q0)
    .section .text;
    .global _comp_process;
_comp_process:
    ENTER;
    I4 = R4;
    // DAG1 fields of the argument block through I12, a DAG2 copy (a DAG register is not
    // loaded or stored through its own DAG, PGR 6-15, 9-13)
    I12 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F9 = DM(0, I4);
    F10 = DM(1, I4);
    F11 = DM(2, I4);
    B0 = PM(3, I12);
    L0 = 19;
    R15 = 128;
    LCNTR = R0, DO .Lcp UNTIL LCE;
    F8 = DM(I1, M6);
    F1 = ABS F8, F12 = DM(I0, M6);     // 1e-6
    F2 = PASS F11;
    COMP(F1, F9);
    IF GT F2 = PASS F10;
    F3 = F1 - F9, F13 = DM(I0, M6);    // 1.0
    F3 = F2 * F3;
    F9 = F9 + F3;                      // envelope
    F1 = MAX(F9, F12);
    R2 = LOGB F1;
    R3 = -R2;
    F4 = SCALB F1 BY R3;               // mantissa in [1, 2)
    F4 = F4 - F13, F5 = DM(I0, M6);    // m - 1; p4
    F6 = F5 * F4, F5 = DM(I0, M6);     // p3
    F6 = F6 + F5, F5 = DM(I0, M6);     // p2
    F6 = F6 * F4;
    F6 = F6 + F5, F5 = DM(I0, M6);     // p1
    F6 = F6 * F4;
    F6 = F6 + F5, F5 = DM(I0, M6);     // p0
    F6 = F6 * F4;
    F6 = F6 + F5, F5 = DM(I0, M6);     // 6.0206
    F7 = FLOAT R2;
    F6 = F7 + F6;                      // log2 e
    F6 = F5 * F6, F5 = DM(I0, M6);     // level; threshold
    F6 = F5 - F6, F5 = DM(I0, M6);     // slope
    F6 = F6 * F5;
    R7 = R7 - R7;
    F6 = MIN(F6, F7), F5 = DM(I0, M6); // make-up
    F6 = F6 + F5, F5 = DM(I0, M6);     // gain dB; 1/6.0206
    F6 = F6 * F5, F5 = DM(I0, M6);     // 126
    F6 = CLIP F6 BY F5, F5 = DM(I0, M6); // 128
    F6 = F6 + F5;
    R2 = TRUNC F6;
    F7 = FLOAT R2;
    F4 = F6 - F7, F5 = DM(I0, M6);     // fraction; q4
    F6 = F5 * F4, F5 = DM(I0, M6);     // q3
    F6 = F6 + F5, F5 = DM(I0, M6);     // q2
    F6 = F6 * F4;
    F6 = F6 + F5, F5 = DM(I0, M6);     // q1
    F6 = F6 * F4;
    F6 = F6 + F5, F5 = DM(I0, M6);     // q0
    F6 = F6 * F4;
    F6 = F6 + F5;
    R2 = R2 - R15;
    F6 = SCALB F6 BY R2;
    F6 = F6 * F8;
.Lcp:
    DM(I2, M6) = F6;
    DM(0, I4) = F9;
    LEAVE;
