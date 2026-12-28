// Noise gate with peak envelope follower and hysteresis (sound_ref::fx::Gate).
// void gate_process(state *s, const float *in, float *out, int n)
// state: [0] envelope [1] attack k [2] release k [3] open [4] close [5] gain k [6] gain
//        [7] target (0.0 closed, 1.0 open)
    .section .text;
    .global _gate_process;
_gate_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R4 = DM(1, I6);
    F9 = DM(0, I4);
    F10 = DM(1, I4);
    F11 = DM(2, I4);
    F12 = DM(3, I4);
    F13 = DM(4, I4);
    F5 = DM(5, I4);
    F6 = DM(6, I4);
    F7 = DM(7, I4);
    R0 = R0 - R0;              // 0.0
    R14 = 0x3F800000;          // 1.0
    LCNTR = R4, DO .Lgt UNTIL LCE;
    F8 = DM(I1, M6);
    F1 = ABS F8;
    F2 = PASS F11;
    COMP(F1, F9);
    IF GT F2 = PASS F10;       // attack while rising
    F3 = F1 - F9;
    F3 = F2 * F3;
    F9 = F9 + F3;              // envelope
    COMP(F9, F12);
    IF GT F7 = PASS F14;       // open
    COMP(F9, F13);
    IF LT F7 = PASS F0;        // close
    F3 = F7 - F6;
    F3 = F5 * F3;
    F6 = F6 + F3;              // gain
    F3 = F6 * F8;
.Lgt:
    DM(I2, M6) = F3;
    DM(0, I4) = F9;
    DM(6, I4) = F6;
    DM(7, I4) = F7;
    LEAVE;
