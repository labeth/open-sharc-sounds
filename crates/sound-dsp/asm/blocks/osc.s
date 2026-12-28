// Band-limited saw / square oscillator with PolyBLEP (sound_ref::fx::Osc; Valimaki and
// Huovilainen 2007). Output = oscillator x input (input 1.0 for a plain oscillator).
// void osc_process(state *s, const float *in, float *out, int n)
// state: [0] phase [1] dt [2] 1/dt [3] 0 saw, 1 square
    .section .text;
    .global _osc_process;
_osc_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R4 = DM(1, I6);
    F9 = DM(0, I4);
    F10 = DM(1, I4);
    F11 = DM(2, I4);
    R12 = 0x3F800000;          // 1.0
    R15 = 0x3F000000;          // 0.5
    F13 = F12 - F10;           // 1 - dt
    R0 = DM(3, I4);
    R0 = PASS R0;
    IF NE JUMP .Losq;
    LCNTR = R4, DO .Losaw UNTIL LCE;
    F0 = PASS F9;
    CALL .Lblep;
    F4 = F9 + F9;
    F4 = F4 - F12;
    F4 = F4 - F1;              // 2t - 1 - blep(t)
    F9 = F9 + F10;
    COMP(F9, F12);
    IF GE F9 = F9 - F12;
    F5 = DM(I1, M6);
    F4 = F5 * F4;
.Losaw:
    DM(I2, M6) = F4;
    JUMP .Losdone;
.Losq:
    LCNTR = R4, DO .Lossq UNTIL LCE;
    F0 = PASS F9;
    CALL .Lblep;
    F6 = PASS F1;
    F0 = F9 + F15;
    COMP(F0, F12);
    IF GE F0 = F0 - F12;
    CALL .Lblep;
    F4 = PASS F12;
    COMP(F9, F15);
    IF GE F4 = -F4;            // +1 below half a period, -1 above
    F4 = F4 + F6;
    F4 = F4 - F1;
    F9 = F9 + F10;
    COMP(F9, F12);
    IF GE F9 = F9 - F12;
    F5 = DM(I1, M6);
    F4 = F5 * F4;
.Lossq:
    DM(I2, M6) = F4;
.Losdone:
    DM(0, I4) = F9;
    LEAVE;
// F1 = polyblep(F0) with F10 = dt, F11 = 1/dt, F12 = 1, F13 = 1 - dt; uses F2, F3.
.Lblep:
    COMP(F0, F10);
    IF LT JUMP .Lb1;
    COMP(F0, F13);
    IF GT JUMP .Lb2;
    RTS (DB);
    R1 = R1 - R1;
    NOP;
.Lb1:
    F2 = F0 * F11;
    F1 = F2 + F2;
    F3 = F2 * F2;
    F1 = F1 - F3;
    RTS (DB);
    F1 = F1 - F12;
    NOP;
.Lb2:
    F2 = F0 - F12;
    F2 = F2 * F11;
    F1 = F2 * F2;
    F1 = F1 + F2;
    RTS (DB);
    F1 = F1 + F2;
    F1 = F1 + F12;
