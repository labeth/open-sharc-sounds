// ADSR envelope with exponential segments (sound_ref::fx::Adsr). Output = envelope x input.
// void adsr_process(state *s, const float *in, float *out, int n)
// state: [0] attack k [1] decay k [2] release k [3] sustain [4] value [5] stage (int)
//        [6] sample count (int) [7] gate length (int)
    .section .text;
    .global _adsr_process;
_adsr_process:
    ENTER;
    I4 = R4;
    I1 = R8;
    I2 = R12;
    R0 = DM(1, I6);
    F8 = DM(0, I4);
    F9 = DM(1, I4);
    F10 = DM(2, I4);
    F11 = DM(3, I4);
    F4 = DM(4, I4);
    R5 = DM(5, I4);
    R6 = DM(6, I4);
    R7 = DM(7, I4);
    R12 = 0x3F800000;          // 1.0
    R13 = 0x3F99999A;          // 1.2
    R14 = 1;
    R15 = 2;
    LCNTR = R0, DO .Lad UNTIL LCE;
    COMP(R6, R7);
    IF EQ R5 = PASS R15;       // gate off: release
    R6 = R6 + R14;
    R5 = PASS R5;
    IF EQ JUMP .La;
    R1 = R5 - R14;
    IF EQ JUMP .Ld;
    R3 = R3 - R3;              // release towards 0
    F3 = F3 - F4;
    F3 = F10 * F3;
    JUMP .Lv (DB);
    F4 = F4 + F3;
    NOP;
.Ld:
    F3 = F11 - F4;
    F3 = F9 * F3;
    JUMP .Lv (DB);
    F4 = F4 + F3;
    NOP;
.La:
    F3 = F13 - F4;
    F3 = F8 * F3;
    F4 = F4 + F3;
    COMP(F4, F12);
    IF GE R5 = PASS R14;
    IF GE F4 = PASS F12;
.Lv:
    F2 = DM(I1, M6);
    F2 = F2 * F4;
.Lad:
    DM(I2, M6) = F2;
    DM(4, I4) = F4;
    DM(5, I4) = R5;
    DM(6, I4) = R6;
    LEAVE;
