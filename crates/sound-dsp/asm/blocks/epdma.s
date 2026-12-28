// Block streaming of DDR2 delay lines through EP DMA channel 0 (HWR ch. 3 "External port
// DMA", chained TCBs: CP, EM, EI, C, IM, II with CP pointing at the next TCB's II word, bit 20
// the next TCB's direction, 1 = internal to external).
// void epdma_lines(ctx *c): for every line, write its internal B-word buffer back to DDR2 at
// the line position, then read the next block's oldest B samples into it; the TCB external
// addresses are advanced here, the chain is started and polled until done (DMAC0.DMAS), so
// the measured cycles include the whole transfer (conservative: no overlap with processing).
// ctx: [0] lines [1] first TCB pointer (II address | direction) [2] B, then per line 5 words:
// [address of the write TCB's EI] [address of the read TCB's EI] [base] [length] [position]
    .section .text;
    .global _epdma_lines;
_epdma_lines:
    ENTER;
    I4 = R4;
    R0 = DM(0, I4);
    R2 = DM(2, I4);
    I3 = I4;
    MODIFY(I3, 3);
    LCNTR = R0, DO .Lep_l UNTIL LCE;
    // through R1: a DAG register is not loaded through its own DAG (PGR 6-15, 9-13)
    R1 = DM(0, I3);            // write TCB EI
    I0 = R1;
    R1 = DM(1, I3);            // read TCB EI
    I1 = R1;
    R4 = DM(2, I3);            // base
    R5 = DM(3, I3);            // length
    R6 = DM(4, I3);            // position
    R7 = R4 + R6;
    DM(0, I0) = R7;            // write back at the current position
    R6 = R6 + R2;
    COMP(R6, R5);
    IF GE R6 = R6 - R5;
    R7 = R4 + R6;
    DM(0, I1) = R7;            // read the next block's oldest samples
    DM(4, I3) = R6;
.Lep_l:
    MODIFY(I3, 5);
    R0 = 0;
    DM(0x180B) = R0;           // DMAC0 = 0
    R0 = 0x105;
    DM(0x180B) = R0;           // DEN | CHEN | OFCEN (direction per TCB)
    R0 = DM(1, I4);
    DM(0x1826) = R0;           // CPEP0: start the chain
.Lep_w:
    R0 = DM(0x180B);
    BTST R0 BY 20;
    IF NOT SZ JUMP .Lep_w;     // DMAS: chain still running
    LEAVE;
