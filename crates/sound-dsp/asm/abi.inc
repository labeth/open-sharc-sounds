// Function entry/exit for hand-written kernels following the sharc-cc ABI
// (open-sharc-toolchain docs/abi.md): every callee-saved register is pushed on entry, so a
// kernel may use all data, I, M (except M5-M7, M13-M15 and I6/I7) and L registers freely.
// L registers are cleared and SIMD/broadcast/circular modes restored before returning.
// ENTER sets CBUFEN (circular buffering, MODE1 bit 24, PGR A-4) whatever the caller had.
// MODE1 is saved too. A DAG1 register (I0-I5, M0-M3) is never the data of an access through
// I7/I6, DAG1 index registers themselves (PGR 6-15, 9-13): those move through R2 (scratch, and
// free on entry and exit). Cost: about 42 cycles in, 47 out, per call (amortised over a block).

#define ENTER \
    DM(I7, M7) = R3;  DM(I7, M7) = R5;  DM(I7, M7) = R6;  DM(I7, M7) = R7; \
    DM(I7, M7) = R9;  DM(I7, M7) = R10; DM(I7, M7) = R11; DM(I7, M7) = R13; \
    DM(I7, M7) = R14; DM(I7, M7) = R15; \
    R2 = I0; DM(I7, M7) = R2; R2 = I1; DM(I7, M7) = R2; \
    R2 = I2; DM(I7, M7) = R2; R2 = I3; DM(I7, M7) = R2; \
    R2 = I5; DM(I7, M7) = R2; DM(I7, M7) = I8; \
    DM(I7, M7) = I9;  DM(I7, M7) = I10; DM(I7, M7) = I11; DM(I7, M7) = I14; \
    DM(I7, M7) = I15; \
    R2 = M0; DM(I7, M7) = R2; R2 = M1; DM(I7, M7) = R2; \
    R2 = M2; DM(I7, M7) = R2; R2 = M3; DM(I7, M7) = R2; \
    DM(I7, M7) = M8;  DM(I7, M7) = M9;  DM(I7, M7) = M10; \
    DM(I7, M7) = M11; DM(I7, M7) = MODE1; \
    BIT SET MODE1 0x1000000

// MODE1 (SIMD, broadcast, circular buffering bits), L registers zero, saved registers back,
// return. The return address is loaded first, so the JUMP does not wait for it (DAG register
// load stall, PGR 4-114).
#define LEAVE \
    I12 = DM(-1, I6); \
    L0 = 0; L1 = 0; L2 = 0; L3 = 0; L4 = 0; L5 = 0; L8 = 0; L9 = 0; \
    L10 = 0; L11 = 0; L12 = 0; L13 = 0; L14 = 0; L15 = 0; \
    R3 = DM(-2, I6);  R5 = DM(-3, I6);  R6 = DM(-4, I6);  R7 = DM(-5, I6); \
    R9 = DM(-6, I6);  R10 = DM(-7, I6); R11 = DM(-8, I6); R13 = DM(-9, I6); \
    R14 = DM(-10, I6); R15 = DM(-11, I6); \
    R2 = DM(-12, I6); I0 = R2; R2 = DM(-13, I6); I1 = R2; \
    R2 = DM(-14, I6); I2 = R2; R2 = DM(-15, I6); I3 = R2; \
    R2 = DM(-16, I6); I5 = R2; I8 = DM(-17, I6); \
    I9 = DM(-18, I6); I10 = DM(-19, I6); I11 = DM(-20, I6); I14 = DM(-21, I6); \
    I15 = DM(-22, I6); \
    R2 = DM(-23, I6); M0 = R2; R2 = DM(-24, I6); M1 = R2; \
    R2 = DM(-25, I6); M2 = R2; R2 = DM(-26, I6); M3 = R2; \
    M8 = DM(-27, I6); M9 = DM(-28, I6); M10 = DM(-29, I6); \
    M11 = DM(-30, I6); MODE1 = DM(-31, I6); NOP; \
    JUMP (M14, I12) (DB); \
    NOP; \
    RFRAME

// MODE1 bits (PGR table A-2).
#define M1_PEYEN 0x200000
#define M1_BDCST9 0x400000
#define M1_BDCST1 0x800000
#define M1_CBUFEN 0x1000000
