// sharc-cc-flags: -fdouble64
/* ENGMODEL-OWNER-UNIT: FU-SND-DSP
 * SPDX-License-Identifier: GPL-3.0-or-later
 * Light amp block; see lightamp.h. The tone stack design is sound_ref::port::Tonestack::
 * design64_l operation for operation in IEEE 754 binary64 (sharc-cc -fdouble64, software
 * doubles, open-sharc-toolchain docs/abi.md), the taper and gate levels use la_exp2, the same
 * arithmetic as sound_ref::fx::exp2_dsp in binary32.
 */
#include "lightamp.h"

void gate_process(uint32_t *s, const float *x, float *y, int n);
void tube_process(uint32_t *s, const float *x, float *y, int n);
void iir3_process(uint32_t *s, const float *x, float *y, int n);

typedef union {
    float f;
    uint32_t u;
} la_word;

/* TRLC-LINKS: REQ-SND-200 */
static uint32_t la_bits(float f)
{
    la_word w;
    w.f = f;
    return w.u;
}

/* TRLC-LINKS: REQ-SND-200 */
float la_exp2(float x)
{
    float xb, f, poly;
    int i;
    la_word s;
    if (x < -126.0f)
        x = -126.0f;
    if (x > 126.0f)
        x = 126.0f;
    xb = x + 128.0f;
    i = (int)xb;
    f = xb - (float)i;
    poly = (((0.013701987f * f + 0.05174427f) * f + 0.24154983f) * f + 0.6930039f) * f + 1.0f;
    s.u = (uint32_t)(i - 128 + 127) << 23;
    return poly * s.f;
}

static const double la_r[3][4] = {
    {250e3, 1e6, 25e3, 56e3},   /* tweed-style */
    {250e3, 250e3, 25e3, 100e3}, /* modern high-gain style */
    {250e3, 250e3, 10e3, 100e3}, /* clean-style, scooped mid */
};
static const double la_c[3][3] = {
    {250e-12, 20e-9, 20e-9},
    {250e-12, 100e-9, 47e-9},
    {120e-12, 100e-9, 47e-9},
};

/* TRLC-LINKS: REQ-SND-200 */
void la_tonestack(int model, float bass, float middle, float treble, double sr, uint32_t out[7])
{
    double r1, r2, r3, r4, c1, c2, c3, t, m, l, b1, b2, b3, a0, a1, a2, a3, c, c2_, c3_, n;
    double bb[4], aa[4];
    int k;
    if (model < 0 || model > 2)
        model = 0;
    r1 = la_r[model][0];
    r2 = la_r[model][1];
    r3 = la_r[model][2];
    r4 = la_r[model][3];
    c1 = la_c[model][0];
    c2 = la_c[model][1];
    c3 = la_c[model][2];
    t = (double)treble;
    m = (double)middle;
    l = (double)la_exp2(4.9051803f * (bass - 1.0f));
    b1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
    b2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4)
        - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + m * (c1 * c3 * r1 * r3 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4)
        + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
        + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
    b3 = l * m * (c1 * c2 * c3 * r1 * r2 * r3 + c1 * c2 * c3 * r2 * r3 * r4)
        - m * m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
        + m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
        + t * c1 * c2 * c3 * r1 * r3 * r4
        - t * m * c1 * c2 * c3 * r1 * r3 * r4
        + t * l * c1 * c2 * c3 * r1 * r2 * r4;
    a0 = 1.0;
    a1 = (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4)
        + m * c3 * r3
        + l * (c1 * r2 + c2 * r2);
    a2 = m * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
        - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
        + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4)
        + (c1 * c2 * r1 * r4
            + c1 * c3 * r1 * r4
            + c1 * c2 * r3 * r4
            + c1 * c2 * r1 * r3
            + c1 * c3 * r3 * r4
            + c2 * c3 * r3 * r4);
    a3 = l * m * (c1 * c2 * c3 * r1 * r2 * r3 + c1 * c2 * c3 * r2 * r3 * r4)
        - m * m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
        + m * (c1 * c2 * c3 * r3 * r3 * r4 + c1 * c2 * c3 * r1 * r3 * r3
            - c1 * c2 * c3 * r1 * r3 * r4)
        + l * c1 * c2 * c3 * r1 * r2 * r4
        + c1 * c2 * c3 * r1 * r3 * r4;
    c = 2.0 * sr;
    c2_ = c * c;
    c3_ = c * c * c;
    bb[0] = -b1 * c - b2 * c2_ - b3 * c3_;
    bb[1] = -b1 * c + b2 * c2_ + 3.0 * b3 * c3_;
    bb[2] = b1 * c + b2 * c2_ - 3.0 * b3 * c3_;
    bb[3] = b1 * c - b2 * c2_ + b3 * c3_;
    aa[0] = -a0 - a1 * c - a2 * c2_ - a3 * c3_;
    aa[1] = -3.0 * a0 - a1 * c + a2 * c2_ + 3.0 * a3 * c3_;
    aa[2] = -3.0 * a0 + a1 * c + a2 * c2_ - 3.0 * a3 * c3_;
    aa[3] = -a0 + a1 * c - a2 * c2_ + a3 * c3_;
    n = aa[0];
    for (k = 0; k < 4; k++)
        out[k] = la_bits((float)(bb[k] / n));
    for (k = 0; k < 3; k++)
        out[4 + k] = la_bits((float)(aa[k + 1] / n));
}

/* TRLC-LINKS: REQ-SND-200 */
static void la_tube(uint32_t *st, const float *table)
{
    int k;
    for (k = 0; k < 19; k++)
        st[k] = la_tube_init[k];
    st[19] = 0;
    st[20] = (uint32_t)table;
}

/* TRLC-LINKS: REQ-SND-200 */
void la_init(la_state *s, const float *table)
{
    int k;
    for (k = 0; k < 8; k++)
        s->gate[k] = la_gate_init[k];
    la_tube(s->pre1, table);
    la_tube(s->pre2, table);
    la_tube(s->power, table);
    for (k = 0; k < 10; k++)
        s->tone[k] = 0;
}

/* TRLC-LINKS: REQ-SND-200 */
void la_set(la_state *s, const float p[LA_NPARAMS])
{
    float open = la_exp2(p[0] * 0.1660964f);
    s->gate[3] = la_bits(open);
    s->gate[4] = la_bits(open * 0.5011872f);
    s->pre1[19] = la_bits(p[1]);
    s->pre2[19] = la_bits(p[2]);
    la_tonestack((int)p[3], p[4], p[5], p[6], 48000.0, s->tone);
    s->power[19] = la_bits(p[7]);
}

/* TRLC-LINKS: REQ-SND-200 */
void la_process(la_state *s, const float *x, float *y, int n)
{
    gate_process(s->gate, x, y, n);
    tube_process(s->pre1, y, y, n);
    tube_process(s->pre2, y, y, n);
    iir3_process(s->tone, y, y, n);
    tube_process(s->power, y, y, n);
}
