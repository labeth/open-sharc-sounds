// Modulated delay with linear interpolation and feedback: chorus, flanger, vibrato
// (sound_ref::fx::ModDelay). LFO: quadrature oscillator (rotation by w each sample).
// void moddelay_process(state *s, const float *in, float *out, int n)
// state: [0] buffer, [1] length, [2] write pointer, [3] base delay, [4] depth, [5] c, [6] s,
//        [7] cos w, [8] sin w, [9] feedback, [10] dry, [11] wet.
// The buffer is a circular buffer (B3/L3 write, B5/L5 read, PGR 6-23); the integer part of
// the delay moves a copy of the write pointer by MODIFY, which wraps circularly.
    .section .text;
    .global _moddelay_process;
_moddelay_process:
    ENTER;
    I4 = R4;
    // DAG1 fields of the argument block through I12, a DAG2 copy (a DAG register is not
    // loaded or stored through its own DAG, PGR 6-15, 9-13)
    I12 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    B3 = PM(0, I12);
    L3 = PM(1, I12);
    B5 = PM(0, I12);
    L5 = PM(1, I12);
    I3 = PM(2, I12);
    F9 = DM(3, I4);
    F10 = DM(4, I4);
    F12 = DM(5, I4);
    F13 = DM(6, I4);
    F14 = DM(7, I4);
    F15 = DM(8, I4);
    F11 = DM(9, I4);
    F2 = DM(10, I4);
    F3 = DM(11, I4);
    LCNTR = R0, DO .Lmd UNTIL LCE;
    F8 = DM(I1, M6);           // x
    F0 = F10 * F13;            // depth s
    F0 = F9 + F0;              // d
    R1 = TRUNC F0;             // integer part
    F4 = FLOAT R1;
    F4 = F0 - F4;              // fraction
    R1 = -R1;
    M0 = R1;
    I5 = I3;
    F5 = F12 * F14;            // LFO rotation (also hides the M0/I5 load latency)
    F6 = F13 * F15;
    F5 = F5 - F6;              // c'
    F6 = F13 * F14;
    F7 = F12 * F15;
    F13 = F6 + F7;             // s'
    F12 = PASS F5;
    MODIFY(I5, M0);            // w - di
    F6 = DM(I5, M7);           // a = buf[w - di]
    F7 = DM(I5, M7);           // b = buf[w - di - 1]
    F7 = F7 - F6;
    F7 = F4 * F7;
    F6 = F6 + F7;              // r
    F7 = F11 * F6;
    F7 = F8 + F7;
    DM(I3, M6) = F7;           // buf[w] = x + fb r
    F7 = F2 * F8;
    F5 = F3 * F6;
    F7 = F7 + F5;
.Lmd:
    DM(I2, M6) = F7;
    DM(5, I4) = F12;
    DM(6, I4) = F13;
    PM(2, I12) = I3;
    LEAVE;
