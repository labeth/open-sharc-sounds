// Vector helpers for block schedulers (NUPOLS segment rings, mixing).
// void vec_add(float *dst, const float *src, int n)   dst[i] += src[i]
// void vec_copy(float *dst, const float *src, int n)  dst[i] = src[i]
    .section .text;
    .global _vec_add;
_vec_add:
    ENTER;
    I0 = R4;
    I1 = R4;
    I8 = R8;
    LCNTR = R12, DO .Lva UNTIL LCE;
    F0 = DM(I0, M6), F4 = PM(I8, M14);
    F0 = F0 + F4;
.Lva:
    DM(I1, M6) = F0;
    LEAVE;
    .global _vec_copy;
_vec_copy:
    ENTER;
    I1 = R4;
    I8 = R8;
    LCNTR = R12, DO .Lvc UNTIL LCE;
    F0 = PM(I8, M14);
.Lvc:
    DM(I1, M6) = F0;
    LEAVE;
