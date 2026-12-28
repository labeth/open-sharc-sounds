// Third-order IIR, transposed direct form II (the Guitarix tone stack, sound_ref::port::Tonestack;
// coefficients from the knob positions are computed by the host in f64).
// void iir3_process(state *s, const float *in, float *out, int n)
// state: [0..3] b0..b3 [4..6] a1..a3 [7..9] z0..z2
    .section .text;
    .global _iir3_process;
_iir3_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F4 = DM(0, I4); F5 = DM(1, I4); F6 = DM(2, I4); F7 = DM(3, I4);
    F9 = DM(4, I4); F10 = DM(5, I4); F11 = DM(6, I4);
    F12 = DM(7, I4); F13 = DM(8, I4); F14 = DM(9, I4);
    LCNTR = R0, DO .Li3 UNTIL LCE;
    F0 = DM(I1, M6);
    F1 = F4 * F0;
    F1 = F1 + F12;             // y
    F2 = F5 * F0;
    F2 = F2 + F13;
    F3 = F9 * F1;
    F12 = F2 - F3;             // z0
    F2 = F6 * F0;
    F2 = F2 + F14;
    F3 = F10 * F1;
    F13 = F2 - F3;             // z1
    F2 = F7 * F0;
    F3 = F11 * F1;
    F14 = F2 - F3;             // z2
.Li3:
    DM(I2, M6) = F1;
    DM(7, I4) = F12; DM(8, I4) = F13; DM(9, I4) = F14;
    LEAVE;
