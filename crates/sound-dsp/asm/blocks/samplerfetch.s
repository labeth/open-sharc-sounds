// Per-block sample windows for the streamed sampler (blocks::sampler_streamed): for every
// voice, EP DMA channel 0 copies from DDR2 (one sign-extended sample per word) the samples the
// voice can read in this block into an internal window, in two parts: from trunc(pos) up to
// ceil(end) (the guard sample), then from the loop start. The voice's sample-0 address becomes
// window - trunc(pos), and word 8 of the voice the address step taken when it loops
// (sampler_stream). The chain is started and waited for (conservative: no overlap).
// void sampler_fetch(ctx *c)
// ctx: [0] voices [1] first TCB pointer, then per voice 7 words: [0] voice state [1] window
// [2] Wn (part 1 at most) [3] DDR2 address of sample 0 [4] TCB 1 [5] TCB 2 [6] window size
    .section .text;
    .global _sampler_fetch;
_sampler_fetch:
    ENTER;
    I4 = R4;
    R0 = DM(0, I4);
    I3 = I4;
    MODIFY(I3, 2);
    LCNTR = R0, DO .Lsf_v UNTIL LCE;
    // through R1 (written below before it is read): a DAG register is not loaded through its own DAG (PGR 6-15, 9-13)
    R1 = DM(0, I3);
    I0 = R1;
    R9 = DM(1, I3);            // window
    R10 = DM(2, I3);           // Wn
    R7 = DM(3, I3);            // DDR2 sample 0
    R1 = DM(4, I3);
    I1 = R1;
    R1 = DM(5, I3);
    I2 = R1;
    F8 = DM(0, I0);            // position
    R1 = TRUNC F8;             // i0
    R2 = R9 - R1;
    DM(2, I0) = R2;            // sample 0 seen through the window
    F11 = DM(3, I0);           // end
    R2 = TRUNC F11;
    F3 = FLOAT R2;
    COMP(F3, F11);
    IF LT R2 = R2 + 1;         // ceil(end)
    R2 = R2 + 1;
    R3 = R2 - R1;              // part 1: i0 ..= ceil(end), at most Wn
    COMP(R3, R10);
    IF GT R3 = PASS R10;
    F12 = DM(4, I0);           // loop length
    F4 = F11 - F12;
    R4 = TRUNC F4;             // loop start (lowest index after a wrap)
    F12 = PASS F12;
    IF EQ R4 = R4 - R4;        // one-shot: part 2 unused, read from sample 0
    R5 = R3 + R1;
    R5 = R5 - R4;
    DM(8, I0) = R5;            // address step on a loop: window + c1 - ls - (window - i0)
    R5 = R7 + R1;
    DM(2, I1) = R5;            // TCB 1: EI, C, II
    DM(3, I1) = R3;
    DM(5, I1) = R9;
    R5 = R7 + R4;
    DM(2, I2) = R5;            // TCB 2
    R6 = DM(6, I3);
    R6 = R6 - R3;
    DM(3, I2) = R6;
    R6 = R9 + R3;
    DM(5, I2) = R6;
.Lsf_v:
    MODIFY(I3, 7);
    R0 = 0;
    DM(0x180B) = R0;           // DMAC0 = 0
    R0 = 5;
    DM(0x180B) = R0;           // DEN | CHEN, external to internal
    R0 = DM(1, I4);
    DM(0x1826) = R0;           // CPEP0: start
.Lsf_w:
    R0 = DM(0x180B);
    BTST R0 BY 20;
    IF NOT SZ JUMP .Lsf_w;
    LEAVE;
