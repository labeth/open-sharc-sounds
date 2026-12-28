// Biquad cascade, transposed direct form II (sound_ref::fx::BiquadCascade).
// void biquad_process(state *s, const float *in, float *out, int n)
// state: [0] nsec, [1] coefficients (b0 b1 b2 a1 a2 per section, PM block 2),
//        [2] z (z0 z1 per section, DM).
// Per section 8 instructions (multiplier/ALU multifunctions, PGR 12-14); coefficient and state
// pointers are circular over the whole cascade so they rewind by themselves every sample.
    .section .text;
    .global _biquad_process;
_biquad_process:
    ENTER;
    I4 = R4;
    // DAG1 fields of the argument block through I12, a DAG2 copy (a DAG register is not
    // loaded or stored through its own DAG, PGR 6-15, 9-13)
    I12 = R4;
    R2 = 5;
    R5 = DM(0, I4);
    R1 = R5 * R2 (SSI);
    B8 = DM(1, I4);
    L8 = R1;
    R1 = R5 + R5;
    B0 = PM(2, I12);
    L0 = R1;
    B3 = PM(2, I12);
    L3 = R1;
    I1 = R8;
    I2 = R12;
    R3 = DM(1, I6);
    LCNTR = R3, DO .Lbq_s UNTIL LCE;
    F0 = DM(I1, M6);
    LCNTR = R5, DO .Lbq_k UNTIL LCE;
    F12 = DM(I0, M6), F4 = PM(I8, M14);                  // z0, b0
    F8 = F0 * F4, F13 = DM(I0, M6), F4 = PM(I8, M14);    // b0 x; z1; b1
    F9 = F0 * F4, F1 = F8 + F12, F4 = PM(I8, M14);       // b1 x; y; b2
    F10 = F0 * F4, F9 = F9 + F13, F4 = PM(I8, M14);      // b2 x; b1 x + z1; a1
    F12 = F1 * F4, F4 = PM(I8, M14);                     // a1 y; a2
    F13 = F1 * F4, F9 = F9 - F12;                        // a2 y; z0'
    F10 = F10 - F13, DM(I3, M6) = F9;                    // z1'
.Lbq_k:
    F0 = PASS F1, DM(I3, M6) = F10;
.Lbq_s:
    DM(I2, M6) = F0;
    LEAVE;
