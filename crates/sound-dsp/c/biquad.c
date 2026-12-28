/* ENGMODEL-OWNER-UNIT: FU-SND-DSP
 * Biquad cascade, transposed direct form II (one state pair per section).
 * Coefficients per section: b0, b1, b2, a1, a2 (a0 = 1). */
typedef struct {
    int nsec;
    const float *coef; /* 5 per section */
    float *st;         /* 2 per section */
} biquad_state;

/* TRLC-LINKS: REQ-SND-200 */
void biquad_process(biquad_state *s, const float *in, float *out, int n)
{
    for (int i = 0; i < n; i++) {
        float x = in[i];
        const float *c = s->coef;
        float *z = s->st;
        for (int k = 0; k < s->nsec; k++) {
            float y = c[0] * x + z[0];
            z[0] = c[1] * x - c[3] * y + z[1];
            z[1] = c[2] * x - c[4] * y;
            x = y;
            c += 5;
            z += 2;
        }
        out[i] = x;
    }
}
