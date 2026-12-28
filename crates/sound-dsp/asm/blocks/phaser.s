// Phaser: first-order allpass cascade with an LFO-swept coefficient and feedback
// (sound_ref::fx::Phaser).
// void phaser_process(state *s, const float *in, float *out, int n)
// state: [0] stages, [1] x1 (PM), [2] y1 (DM), [3] center, [4] width, [5] feedback,
//        [6] last, [7] c, [8] s, [9] cos w, [10] sin w.
    .section .text;
    .global _phaser_process;
_phaser_process:
    ENTER;
    I4 = R4;
    // DAG1 fields of the argument block through I12, a DAG2 copy (a DAG register is not
    // loaded or stored through its own DAG, PGR 6-15, 9-13)
    I12 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    R4 = DM(0, I4);
    B8 = DM(1, I4);
    L8 = R4;
    B0 = PM(2, I12);
    L0 = R4;
    F1 = DM(3, I4);
    F2 = DM(4, I4);
    F3 = DM(5, I4);
    F10 = DM(6, I4);
    F12 = DM(7, I4);
    F13 = DM(8, I4);
    F14 = DM(9, I4);
    F15 = DM(10, I4);
    R11 = 0x3F000000;          // 0.5
    LCNTR = R0, DO .Lph UNTIL LCE;
    F8 = DM(I1, M6);           // v
    F0 = F2 * F13;
    F0 = F1 + F0;              // a = center + width s
    F5 = F12 * F14;
    F6 = F13 * F15;
    F5 = F5 - F6;
    F6 = F13 * F14;
    F7 = F12 * F15;
    F13 = F6 + F7;
    F12 = PASS F5;
    F9 = F3 * F10;
    F9 = F8 + F9;              // u = v + fb last
    LCNTR = R4, DO .Lap UNTIL LCE;
    F6 = DM(I0, M5), F7 = PM(I8, M13);   // y1, x1
    F6 = F9 - F6;
    F6 = F0 * F6;
    F6 = F6 + F7, PM(I8, M14) = F9;      // y; x1 = u
.Lap:
    F9 = PASS F6, DM(I0, M6) = F6;       // u = y; y1 = y
    F10 = PASS F9;
    F9 = F8 + F9;
    F9 = F9 * F11;
.Lph:
    DM(I2, M6) = F9;
    DM(6, I4) = F10;
    DM(7, I4) = F12;
    DM(8, I4) = F13;
    LEAVE;
