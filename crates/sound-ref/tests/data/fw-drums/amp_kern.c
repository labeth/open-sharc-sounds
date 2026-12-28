/* SPDX-License-Identifier: GPL-3.0-or-later */
#include "amp_kern.h"
#include "dmath.h"

void amp_bq_run_c(biquad *f, const float *x, float *y, uint32_t n)
{
    float z1 = f->z1, z2 = f->z2, in, out;
    uint32_t i;
    for (i = 0; i < n; i++) {
        in = x[i];
        out = f->b0 * in + z1;
        z1 = f->b1 * in - f->a1 * out + z2;
        z2 = f->b2 * in - f->a2 * out;
        y[i] = out;
    }
    f->z1 = z1;
    f->z2 = z2;
}

void amp_dc_design(biquad *f, float hz)
{
    f->b0 = 1.0f;
    f->b1 = -1.0f;
    f->b2 = 0.0f;
    f->a1 = -(1.0f - DM_2PI * hz / DSP_FS_F);
    f->a2 = 0.0f;
}

/* Monic [7/6] Pade approximant of tanh: the asm uses these constants. */
#define PA1 0.128205135f
#define PA2 0.00279720291f
#define PA3 7.40000723e-6f
#define PB1 0.461538464f
#define PB2 0.0233100224f
#define PB3 0.000207200210f

float amp_pade_tanh(float u)
{
    float x2 = u * u;
    float num = ((PA3 * x2 + PA2) * x2 + PA1) * x2 + 1.0f;
    float den = ((PB3 * x2 + PB2) * x2 + PB1) * x2 + 1.0f;
    return num * u / den;
}

void amp_tri_set(amp_tri *t, float g, float b, float lo, float hi)
{
    t->g = g;
    t->b = b;
    t->lo = lo < -4.97f ? -4.97f : lo;
    t->hi = hi > 4.97f ? 4.97f : hi;
    t->tb = amp_pade_tanh(dm_clamp(b, t->lo, t->hi));
    t->norm = 1.0f / (1.0f - t->tb * t->tb);
}

void amp_tri_run_c(const amp_tri *t, const float *x, float *y, uint32_t n)
{
    uint32_t i;
    float u;
    for (i = 0; i < n; i++) {
        u = dm_clamp(t->g * x[i] + t->b, t->lo, t->hi);
        y[i] = (amp_pade_tanh(u) - t->tb) * t->norm;
    }
}

void amp_os_reset(amp_os *o)
{
    uint32_t i;
    for (i = 0; i < AMP_OS_H; i++)
        o->mhu[i] = o->mhe[i] = o->mho[i] = 0.0f;
}

void amp_os_init(amp_os *o)
{
    uint32_t j;
    float g[AMP_OS_K], sum = 0.0f;
    const float c = (float)(2u * AMP_OS_K - 1u), len = (float)(4u * AMP_OS_K - 2u);
    for (j = 0; j < AMP_OS_K; j++) {
        float m = (float)(2u * j + 1u), i = c + m;
        float w = 0.42f - 0.5f * dm_cos(DM_2PI * i / len) + 0.08f * dm_cos(2.0f * DM_2PI * i / len);
        g[j] = ((j & 1u) ? -1.0f : 1.0f) / (DM_PI * m) * w;
        sum += g[j];
    }
    for (j = 0; j < AMP_OS_K; j++)
        g[j] *= 0.25f / sum; /* DC gain 1: 0.5 + 2 * sum = 1 */
    /* window index m (x[n - m]): taps K-1-j and K+j carry g_j */
    for (j = 0; j < AMP_OS_K; j++) {
        o->mcu[AMP_OS_K - 1u - j] = o->mcu[AMP_OS_K + j] = 2.0f * g[j];
        o->mcd[AMP_OS_K - 1u - j] = o->mcd[AMP_OS_K + j] = g[j];
    }
    o->mcu[AMP_OS_T] = o->mcu[AMP_OS_T + 1u] = 0.0f;
    o->mcd[AMP_OS_T] = o->mcd[AMP_OS_T + 1u] = 0.0f;
    o->cu = o->mcu;
    o->cd = o->mcd;
    o->hu = o->mhu;
    o->he = o->mhe;
    o->ho = o->mho;
    o->n = DSP_BLOCK;
    o->half = 0.5f;
    amp_os_reset(o);
}

static float fir8(const float *c, const float *newest)
{
    float acc = 0.0f;
    uint32_t m;
    for (m = 0; m < AMP_OS_T; m++)
        acc += c[m] * newest[-(int32_t)m];
    return acc;
}

static void shift(float *b, uint32_t n)
{
    uint32_t k;
    for (k = 0; k < AMP_OS_T; k++)
        b[k] = b[k + n];
}

void amp_os_up_c(amp_os *o, const float *x, float *y)
{
    float *b = o->hu + 2;
    uint32_t i, n = o->n;
    for (i = 0; i < n; i++)
        b[AMP_OS_T + i] = x[i];
    for (i = 0; i < n; i++) {
        const float *p = b + AMP_OS_T + i;
        y[2u * i] = p[-(int32_t)AMP_OS_K];
        y[2u * i + 1u] = fir8(o->cu, p);
    }
    shift(b, n);
}

void amp_os_down_c(amp_os *o, const float *x, float *y)
{
    float *e = o->he + 2, *od = o->ho + 2;
    uint32_t i, n = o->n;
    for (i = 0; i < n; i++) {
        e[AMP_OS_T + i] = x[2u * i];
        od[AMP_OS_T + i] = x[2u * i + 1u];
    }
    for (i = 0; i < n; i++) {
        const float *p = od + AMP_OS_T + i - 1u;
        y[i] = fir8(o->cd, p) + o->half * e[AMP_OS_T + i - AMP_OS_K];
    }
    shift(e, n);
    shift(od, n);
}

#ifdef DSP_HOST
void amp_bq_run(biquad *f, const float *x, float *y, uint32_t n) { amp_bq_run_c(f, x, y, n); }
void amp_tri_run(const amp_tri *t, const float *x, float *y, uint32_t n) { amp_tri_run_c(t, x, y, n); }
void amp_os_up(amp_os *o, const float *x, float *y) { amp_os_up_c(o, x, y); }
void amp_os_down(amp_os *o, const float *x, float *y) { amp_os_down_c(o, x, y); }
#endif
