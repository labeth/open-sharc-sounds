// State-variable filter, trapezoidal (sound_ref::fx::Svf; A. Simper, Cytomic 2013).
// void svf_process(state *s, const float *in, float *out, int n)
// state: [0] a1 [1] a2 [2] a3 [3] m0 [4] m1 [5] m2 [6] ic1 [7] ic2
    .section .text;
    .global _svf_process;
_svf_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F4 = DM(0, I4);
    F5 = DM(1, I4);
    F6 = DM(2, I4);
    F7 = DM(3, I4);
    F2 = DM(4, I4);
    F3 = DM(5, I4);
    F14 = DM(6, I4);
    F15 = DM(7, I4);
    LCNTR = R0, DO .Lsv UNTIL LCE;
    F8 = DM(I1, M6);
    F9 = F8 - F15;             // v3 = v0 - ic2
    F10 = F4 * F14;            // a1 ic1
    F11 = F5 * F9;             // a2 v3
    F10 = F10 + F11;           // v1
    F11 = F5 * F14;            // a2 ic1
    F11 = F15 + F11;           // ic2 + a2 ic1
    F12 = F6 * F9;             // a3 v3
    F11 = F11 + F12;           // v2
    F12 = F10 + F10;
    F14 = F12 - F14;           // ic1' = 2 v1 - ic1
    F12 = F11 + F11;
    F15 = F12 - F15;           // ic2' = 2 v2 - ic2
    F12 = F7 * F8;             // m0 v0
    F13 = F2 * F10;            // m1 v1
    F12 = F12 + F13;
    F13 = F3 * F11;            // m2 v2
    F12 = F12 + F13;
.Lsv:
    DM(I2, M6) = F12;
    DM(6, I4) = F14;
    DM(7, I4) = F15;
    LEAVE;
