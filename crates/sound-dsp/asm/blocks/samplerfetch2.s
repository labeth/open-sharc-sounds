// Overlapped sample windows for the streamed sampler (blocks::sampler_streamed2; EP DMA as
// in samplerfetch.s, HWR ch. 3). Two windows per voice: block k reads the one fetched
// during block k-1, while the DMA fills the other with the window predicted for block k+1
// (start trunc(pos + rate B) - 1 after the loop wrap). The prediction is checked against
// the actual position at the next call (start <= trunc(pos) <= start + 3); a miss (new note,
// a wrap decided by rounding) fetches that voice's window synchronously, so the output never
// depends on the prediction. Inactive voices (active word 0) keep their window untouched.
// void sampler_fetch2(ctx *c), called before each block.
// ctx: [0] voices [1] first TCB pointer [2] B (float) [3] parity, then per voice 18 words:
// [0] voice state [1] window 0 [2] window 1 [3] Wn (part 1 at most) [4] DDR2 sample 0
// [5] TCB 1 [6] TCB 2 [7] window size [8] start 0 [9] start 1 [10] step 0 [11] step 1
// [12] valid 0 [13] valid 1 [14] ceil(end) + 1 [15] loop start (0: one-shot) [16] link of
// TCB 2 (scratch) [17] -; words 14 and 15 are set with the voice's region.
// Per-parity slots are addressed with M0 (this block: 1 + p / 8 + p / 10 + p / 12 + p) and
// M1 (next block: 2 - p / 9 - p / 11 - p / 13 - p) as offsets of one base: M0 = p, M1 = 1 - p.
    .section .text;
    .global _sampler_fetch2;
_sampler_fetch2:
    ENTER;
    I4 = R4;
.Lsf2_w:
    R0 = DM(0x180B);
    BTST R0 BY 20;
    IF NOT SZ JUMP .Lsf2_w;    // the previous prefetch chain
    R0 = DM(3, I4);            // parity
    M0 = R0;
    R1 = 1;
    R1 = R1 - R0;
    M1 = R1;
    F14 = DM(2, I4);           // B
    I3 = I4;
    MODIFY(I3, 4);
    R0 = DM(0, I4);
    LCNTR = R0, DO .Lsf2_e UNTIL LCE;
    // through R0, R12 (loaded again below): a DAG register is not loaded through its own DAG (PGR 6-15, 9-13)
    R0 = DM(0, I3);            // voice state
    I0 = R0;
    R0 = DM(7, I0);            // active
    R0 = PASS R0;
    IF EQ JUMP .Lsf2_e;        // idle voice: window kept
    R10 = DM(3, I3);           // Wn
    R7 = DM(4, I3);            // DDR2 sample 0
    R12 = DM(5, I3);
    I1 = R12;
    R12 = DM(6, I3);
    I2 = R12;
    R6 = DM(7, I3);            // window size
    R11 = DM(14, I3);          // ceil(end) + 1
    R12 = DM(15, I3);          // loop start
    F8 = DM(0, I0);            // position
    I5 = I3;
    MODIFY(I5, M0);            // slots of this block's window
    R9 = DM(1, I5);            // window
    R14 = DM(8, I5);           // start
    R15 = DM(12, I5);          // valid
    R1 = TRUNC F8;             // i0
    R15 = PASS R15;
    IF EQ JUMP .Lsf2_sync;
    R0 = R1 - R14;
    IF LT JUMP .Lsf2_sync;
    R2 = 3;
    COMP(R0, R2);
    IF GT JUMP .Lsf2_sync;
    R2 = R9 - R14;             // hit: the prefetched window
    R5 = DM(10, I5);
    DM(2, I0) = R2;
    JUMP .Lsf2_pre (DB);
    DM(8, I0) = R5;
    F14 = DM(2, I4);
.Lsf2_sync:
    // fetch this block's window now: parts from i0, a two-TCB chain on this voice's TCBs
    CALL .Lsf2_parts;
    DM(2, I0) = R2;
    DM(8, I0) = R5;
    R0 = DM(0, I2);
    DM(16, I3) = R0;           // keep TCB 2's link
    R0 = 0;
    DM(0, I2) = R0;
    DM(0x180B) = R0;
    R0 = 0x5;
    DM(0x180B) = R0;           // DEN | CHEN, external to internal
    R0 = I1;
    R2 = 5;
    R0 = R0 + R2;
    R2 = 0x7FFFF;
    R0 = R0 AND R2;
    DM(0x1826) = R0;
.Lsf2_sw:
    R0 = DM(0x180B);
    BTST R0 BY 20;
    IF NOT SZ JUMP .Lsf2_sw;
    R0 = DM(16, I3);
    DM(0, I2) = R0;
    F14 = DM(2, I4);
.Lsf2_pre:
    // predict block k+1: p = pos + rate B, wrapped as the kernel would
    F13 = DM(1, I0);           // rate
    F13 = F13 * F14;
    F13 = F8 + F13;
    F15 = DM(3, I0);           // end
    COMP(F13, F15);
    IF LT JUMP .Lsf2_nw;
    F4 = DM(4, I0);            // loop length
    F4 = PASS F4;
    IF EQ JUMP .Lsf2_os;
    JUMP .Lsf2_nw (DB);
    F13 = F13 - F4;
    NOP;
.Lsf2_os:
    F4 = 1.0;
    F13 = F15 - F4;            // one-shot: parked at end - 1
.Lsf2_nw:
    R1 = TRUNC F13;
    R1 = R1 - 1;
    IF LT R1 = R1 - R1;
    I5 = I3;
    MODIFY(I5, M1);            // slots of the next block's window
    R9 = DM(1, I5);
    CALL .Lsf2_parts;
    DM(8, I5) = R1;
    DM(10, I5) = R5;
    R0 = 1;
    DM(12, I5) = R0;
.Lsf2_e:
    MODIFY(I3, 18);
    R0 = DM(3, I4);
    R1 = 1;
    R0 = R0 XOR R1;
    DM(3, I4) = R0;            // parity for the next block
    R0 = 0;
    DM(0x180B) = R0;
    R0 = 0x5;
    DM(0x180B) = R0;
    R0 = DM(1, I4);
    DM(0x1826) = R0;           // the prefetch chain, no wait
    LEAVE;

// parts of a window starting at R1 = start (R9 window, R10 Wn, R7 DDR2 sample 0, R6 window
// size, R11 ceil(end) + 1, R12 loop start, I1 / I2 TCBs): writes the TCBs, R2 = window -
// start (the kernel's sample-0 address), R5 = the address step on a loop. Uses R0, R3.
.Lsf2_parts:
    R3 = R11 - R1;             // part 1: start ..= ceil(end), at most Wn
    R3 = MIN(R3, R10);
    R0 = R7 + R1;
    DM(2, I1) = R0;
    DM(3, I1) = R3;
    DM(5, I1) = R9;
    R5 = R3 + R1;
    R5 = R5 - R12;
    R0 = R7 + R12;
    DM(2, I2) = R0;
    R0 = R6 - R3;
    DM(3, I2) = R0;
    R0 = R9 + R3;
    RTS (DB);
    DM(5, I2) = R0;
    R2 = R9 - R1;
