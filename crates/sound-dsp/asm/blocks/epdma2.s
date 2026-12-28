// Overlapped block streaming of DDR2 delay lines (EP DMA channel 0, chained TCBs as in
// epdma.s; HWR ch. 3 "External port DMA"). Two internal B-word buffers per line: while the
// kernel works on block k in one, the DMA writes block k-1 back from the other and reads
// block k+1 into it, in the background.
// void epdma_lines2(ctx *c), called before each block:
//   1. wait for the chain started one block earlier (normally finished: it ran during the
//      previous block's processing),
//   2. point the kernel's line state (base, pointer) at the buffer holding block k,
//   3. aim the TCBs at the other buffer (write back at pos - B, read pos + B), advance pos,
//   4. start the chain and return.
// ctx: [0] lines [1] first TCB pointer (II address | direction) [2] B [3] parity
// [4] address of the kernel's first line state (base, length, pointer per line), then per
// line 8 words: [write TCB] [read TCB] [DDR2 base] [length] [position] [buffer A] [buffer B] -
    .section .text;
    .global _epdma_lines2;
_epdma_lines2:
    ENTER;
    I4 = R4;
.Le2_w:
    R0 = DM(0x180B);
    BTST R0 BY 20;
    IF NOT SZ JUMP .Le2_w;     // DMAS: the previous chain is still running
    R0 = DM(0, I4);
    R2 = DM(2, I4);            // B
    R3 = DM(3, I4);            // parity
    // through R8: a DAG register is not loaded through its own DAG (PGR 6-15, 9-13)
    R8 = DM(4, I4);            // kernel line state
    I1 = R8;
    I3 = I4;
    MODIFY(I3, 5);
    LCNTR = R0, DO .Le2_l UNTIL LCE;
    R5 = DM(5, I3);            // buffer A
    R6 = DM(6, I3);            // buffer B
    R3 = PASS R3;
    IF NE JUMP .Le2_sw;
    R7 = PASS R5;              // Y (this block) = A, X = B
    JUMP .Le2_y (DB);
    R9 = PASS R6;
    NOP;
.Le2_sw:
    R7 = PASS R6;              // Y = B, X = A
    R9 = PASS R5;
.Le2_y:
    DM(0, I1) = R7;            // kernel base
    DM(2, I1) = R7;            // kernel pointer
    MODIFY(I1, 3);
    R8 = DM(0, I3);            // write TCB
    I0 = R8;
    R8 = DM(1, I3);            // read TCB
    I2 = R8;
    R10 = DM(2, I3);           // DDR2 base
    R11 = DM(3, I3);           // length
    R13 = DM(4, I3);           // pos
    R14 = R13 - R2;            // write back block k-1 at pos - B
    IF LT R14 = R14 + R11;
    R14 = R14 + R10;
    DM(2, I0) = R14;
    DM(5, I0) = R9;
    R13 = R13 + R2;            // read block k+1 at pos + B
    COMP(R13, R11);
    IF GE R13 = R13 - R11;
    R14 = R13 + R10;
    DM(2, I2) = R14;
    DM(5, I2) = R9;
    DM(4, I3) = R13;           // pos of block k+1
.Le2_l:
    MODIFY(I3, 8);
    R0 = DM(3, I4);
    R1 = 1;
    R0 = R0 XOR R1;
    DM(3, I4) = R0;
    R0 = 0;
    DM(0x180B) = R0;           // DMAC0 = 0
    R0 = 0x105;
    DM(0x180B) = R0;           // DEN | CHEN | OFCEN
    R0 = DM(1, I4);
    DM(0x1826) = R0;           // CPEP0: start, no wait
    LEAVE;
