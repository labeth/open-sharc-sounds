    /* sharc-cc v0.3.2, -O2 -ffast-math -fwcet-safe, of the program in soundc's test a_ring_changed_in_place_has_no_wrong_code */
    .section .text;
    .global _delay;
    .type _delay, @function;
_delay:
.Lwg__delay_1_0:
.Lwg__delay_2_0:
    MODIFY(I7, -2);
    DM(-3, I6) = R5;
    I4 = R4;
    I13 = R8;
    R0 = DM(1, I6);
    R1 = DM(2, I6);
    R2 = 0x0;
    R4 = R1;
    R8 = 0x2;
    R4 = R4 - R8, DM(-2, I6) = R3;
    R8 = 0x3FFFFFFE;
    R3 = R0;
    COMPU(R4, R8), R5 = R1;
    IF GE JUMP .L_delay_10;
    COMPU(R3, R5);
    IF GE JUMP .L_delay_10;
.Lwge__delay_2_0:
    R4 = I4;
    R0 = R4 + R0, R8 = I4;
    B4 = R8;
    I4 = R0;
    L4 = R1;
    R4 = PASS R12;
    IF LE JUMP .L_delay_12;
    R0 = R12 - 1, R4 = I13;
    R1 = R1 - 1;
    R0 = R0 + R1;
    IF AC JUMP .L_delay_15;
    R1 = R8 + R1;
    R8 = R1 - R4;
    COMPU(R8, R0);
    IF LE JUMP .L_delay_15;
    R1 = R12 - 1;
    IF EQ JUMP .L_delay_15;
.Lwge__delay_1_0:
    R12 = PM(I13, 1);
    R4 = DM(0, I4);
    F0 = F4 + F12;
    LCNTR = R1, DO .L_delay_13 UNTIL LCE;
    F8 = F0 + F12, R12 = PM(I13, 1);
    F2 = F2 + F0, R0 = DM(1, I4);
.L_delay_13:
    F0 = F0 + F12, DM(I4, 1) = R8;
    JUMP .L_delay_12 (DB);
.Lwg__delay_1_1:
    F4 = F0 + F12;
    F2 = F2 + F0, DM(I4, 1) = R4;
.Lwge__delay_1_1:
.L_delay_15:
    LCNTR = R12, DO .L_delay_16 UNTIL LCE;
    R1 = DM(0, I4);
    R8 = PM(I13, 1);
    F12 = F1 + F8;
    F0 = F12 + F8;
.L_delay_16:
    F2 = F2 + F12, DM(I4, 1) = R0;
.L_delay_12:
    L4 = 0x0;
    I12 = DM(-1, I6);
    R0 = R2;
    R3 = DM(-2, I6);
    JUMP (M14, I12) (DB);
.Lwg__delay_2_1:
    R5 = DM(-3, I6);
    RFRAME;
.Lwge__delay_2_1:
.L_delay_10:
    R4 = PASS R12;
    IF LE JUMP .L_delay_7;
    LCNTR = R12, DO .L_delay_14 UNTIL LCE;
    M4 = R0;
    R4 = PM(I13, 1);
    R8 = DM(M4, I4);
    F12 = F8 + F4, M4 = R0;
    F8 = F12 + F4;
    F2 = F2 + F12;
    R4 = R0 + 1, DM(M4, I4) = R8;
    COMP(R4, R1), R0 = R4;
.L_delay_14:
    IF GE R0 = R0 XOR R0;
.L_delay_7:
    I12 = DM(-1, I6);
    R0 = R2;
    R3 = DM(-2, I6);
    JUMP (M14, I12) (DB);
    R5 = DM(-3, I6);
    RFRAME;
    .size _delay, . - _delay;
