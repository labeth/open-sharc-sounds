// Sample-player bank (sound_ref::fx::Sampler): 16-bit mono data read through short-word
// addresses with sign extension (MODE1 SSE, PGR A-4), linear interpolation, loop or one-shot.
// void sampler_bank(state *s, const void *events, float *out_l, float *out_r, int n)
// state: [0] voices [1..3] -; per voice 8 words: [0] position [1] rate [2] short-word address
//        of sample 0 (int) [3] end [4] loop length (0: one-shot) [5] gain L [6] gain R
//        [7] active (1.0 / 0.0)
    .section .text;
    .global _sampler_bank;
_sampler_bank:
    ENTER;
    BIT SET MODE1 0x4000;
    I4 = R4;
    I2 = R12;
    R0 = DM(1, I6);            // I1 through R0, not through its own DAG (PGR 6-15)
    I1 = R0;
    R0 = DM(2, I6);
    DM(1, I4) = R0;
    R1 = R1 - R1;
    I5 = I2;
    I9 = I1;
    LCNTR = R0, DO .Lsp_clr UNTIL LCE;
    DM(I5, M6) = F1;
.Lsp_clr:
    PM(I9, M14) = F1;
    R0 = DM(0, I4);
    I3 = I4;
    MODIFY(I3, 4);
    R7 = -15;
    LCNTR = R0, DO .Lsp_v UNTIL LCE;
    F8 = DM(0, I3);
    F9 = DM(1, I3);
    R10 = DM(2, I3);
    F11 = DM(3, I3);
    F12 = DM(4, I3);
    F13 = DM(5, I3);
    F14 = DM(6, I3);
    F15 = DM(7, I3);
    I5 = I2;
    I9 = I1;
    R0 = DM(1, I4);
    LCNTR = R0, DO .Lsp_s UNTIL LCE;
    R1 = TRUNC F8;
    F2 = FLOAT R1;
    R4 = R1 + R10;
    I0 = R4;
    F3 = F8 - F2;              // fraction (hides the I0 load latency)
    NOP;
    R5 = DM(I0, M6);           // sample i (sign-extended short)
    R6 = DM(I0, M6);           // sample i + 1
    F5 = FLOAT R5 BY R7;
    F6 = FLOAT R6 BY R7;
    F6 = F6 - F5;
    F6 = F3 * F6;
    F5 = F5 + F6;
    F5 = F5 * F15;
    F0 = DM(I5, M5);
    F1 = F13 * F5;
    F0 = F0 + F1;
    DM(I5, M6) = F0;
    // advance and wrap first: a CALL must not be among the last three instructions of the
    // loop unless its subroutine returns with RTS (LR) (PGR 4-74); .Lsp_end does not touch
    // F0, F1, F5, F14 or I9, so the right-channel accumulation can follow it
    F8 = F8 + F9;
    COMP(F8, F11);
    IF GE CALL .Lsp_end;
    F0 = PM(I9, M13);
    F1 = F14 * F5;
    F0 = F0 + F1;
.Lsp_s:
    PM(I9, M14) = F0;
    DM(0, I3) = F8;
    DM(1, I3) = F9;
    DM(7, I3) = F15;
.Lsp_v:
    MODIFY(I3, 8);
    LEAVE;
// past the end: loop back, or stop (rate 0, silent, parked inside the data)
.Lsp_end:
    R12 = PASS R12;
    F12 = PASS F12;
    IF GT JUMP .Lsp_loop;
    R15 = R15 - R15;
    R9 = R9 - R9;
    F8 = 1.0;
    RTS (DB);
    F8 = F11 - F8;
    NOP;
.Lsp_loop:
    RTS (DB);
    F8 = F8 - F12;
    NOP;
