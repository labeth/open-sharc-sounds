/* SPDX-License-Identifier: GPL-3.0-or-later */
#include "filt.h"
#include "amp_kern.h"
#include "dmath.h"
#include "block.h"

void bq_reset(biquad *f) { f->z1 = f->z2 = 0.0f; }

void bq_design(biquad *f, uint32_t kind, float hz, float q, float gain_db, float fs)
{
    float w0, cw, sw, alpha, A, a0, b0, b1, b2, a1, a2, sA;
    if (hz < 5.0f)
        hz = 5.0f;
    if (hz > 0.49f * fs)
        hz = 0.49f * fs;
    if (q < 0.05f)
        q = 0.05f;
    w0 = DM_2PI * hz / fs;
    cw = dm_cos(w0);
    sw = dm_sin(w0);
    alpha = sw / (2.0f * q);
    A = dm_db2lin(gain_db * 0.5f); /* sqrt of the linear gain */
    switch (kind) {
    case BQ_LP:
        b1 = 1.0f - cw; b0 = b2 = b1 * 0.5f;
        a0 = 1.0f + alpha; a1 = -2.0f * cw; a2 = 1.0f - alpha;
        break;
    case BQ_HP:
        b1 = -(1.0f + cw); b0 = b2 = (1.0f + cw) * 0.5f;
        a0 = 1.0f + alpha; a1 = -2.0f * cw; a2 = 1.0f - alpha;
        break;
    case BQ_BP:
        b0 = alpha; b1 = 0.0f; b2 = -alpha;
        a0 = 1.0f + alpha; a1 = -2.0f * cw; a2 = 1.0f - alpha;
        break;
    case BQ_PEAK:
        b0 = 1.0f + alpha * A; b1 = -2.0f * cw; b2 = 1.0f - alpha * A;
        a0 = 1.0f + alpha / A; a1 = -2.0f * cw; a2 = 1.0f - alpha / A;
        break;
    case BQ_LSHELF:
        sA = 2.0f * dm_sqrt(A) * alpha;
        b0 = A * ((A + 1.0f) - (A - 1.0f) * cw + sA);
        b1 = 2.0f * A * ((A - 1.0f) - (A + 1.0f) * cw);
        b2 = A * ((A + 1.0f) - (A - 1.0f) * cw - sA);
        a0 = (A + 1.0f) + (A - 1.0f) * cw + sA;
        a1 = -2.0f * ((A - 1.0f) + (A + 1.0f) * cw);
        a2 = (A + 1.0f) + (A - 1.0f) * cw - sA;
        break;
    case BQ_HSHELF:
        sA = 2.0f * dm_sqrt(A) * alpha;
        b0 = A * ((A + 1.0f) + (A - 1.0f) * cw + sA);
        b1 = -2.0f * A * ((A - 1.0f) + (A + 1.0f) * cw);
        b2 = A * ((A + 1.0f) + (A - 1.0f) * cw - sA);
        a0 = (A + 1.0f) - (A - 1.0f) * cw + sA;
        a1 = 2.0f * ((A - 1.0f) - (A + 1.0f) * cw);
        a2 = (A + 1.0f) - (A - 1.0f) * cw - sA;
        break;
    case BQ_NOTCH:
        b0 = 1.0f; b1 = -2.0f * cw; b2 = 1.0f;
        a0 = 1.0f + alpha; a1 = -2.0f * cw; a2 = 1.0f - alpha;
        break;
    default: /* BQ_AP */
        b0 = 1.0f - alpha; b1 = -2.0f * cw; b2 = 1.0f + alpha;
        a0 = 1.0f + alpha; a1 = -2.0f * cw; a2 = 1.0f - alpha;
        break;
    }
    a0 = 1.0f / a0;
    f->b0 = b0 * a0;
    f->b1 = b1 * a0;
    f->b2 = b2 * a0;
    f->a1 = a1 * a0;
    f->a2 = a2 * a0;
}

float bq_tick(biquad *f, float x)
{
    float y = f->b0 * x + f->z1;
    f->z1 = f->b1 * x - f->a1 * y + f->z2;
    f->z2 = f->b2 * x - f->a2 * y;
    return y;
}

void bq_block(biquad *f, const float *x, float *y, uint32_t n)
{
    /* the block loop of amp_bq_run (asm on the SHARC, ~11 cycles a sample against ~80 for
     * the compiled loop; same arithmetic, lib/amp_kern.c on the host) */
    float z1, z2;
    if (n == 0)
        return; /* LCNTR = 0 would loop 2^32 times */
    amp_bq_run(f, x, y, n);
    z1 = f->z1;
    z2 = f->z2;
    /* flush tiny states (the SHARC flushes denormals; the host would slow down instead) */
    if (dm_fabs(z1) < 1e-20f) z1 = 0.0f;
    if (dm_fabs(z2) < 1e-20f) z2 = 0.0f;
    f->z1 = z1;
    f->z2 = z2;
}

void svf_design(svf *f, float hz, float q, float fs)
{
    if (hz < 5.0f)
        hz = 5.0f;
    if (hz > 0.45f * fs)
        hz = 0.45f * fs;
    if (q < 0.5f)
        q = 0.5f;
    f->g = dm_tan(DM_PI * hz / fs);
    f->k = 1.0f / q;
    f->a1 = 1.0f / (1.0f + f->g * (f->g + f->k));
    f->a2 = f->g * f->a1;
    f->a3 = f->g * f->a2;
}

void svf_tick(svf *f, float x, float *lp, float *bp, float *hp)
{
    float v3 = x - f->ic2;
    float v1 = f->a1 * f->ic1 + f->a2 * v3;
    float v2 = f->ic2 + f->a2 * f->ic1 + f->a3 * v3;
    f->ic1 = 2.0f * v1 - f->ic1;
    f->ic2 = 2.0f * v2 - f->ic2;
    *lp = v2;
    *bp = v1;
    *hp = x - f->k * v1 - v2;
}

void op_lp_design(onepole *f, float hz, float fs)
{
    f->a = 1.0f - dm_exp(-DM_2PI * hz / fs);
}

float op_lp(onepole *f, float x)
{
    f->y += f->a * (x - f->y);
    return f->y;
}

void dc_init(dcblock *d, float hz, float fs)
{
    d->r = 1.0f - DM_2PI * hz / fs;
    d->x1 = d->y1 = 0.0f;
}

float dc_tick(dcblock *d, float x)
{
    float y = x - d->x1 + d->r * d->y1;
    d->x1 = x;
    d->y1 = y;
    return y;
}

int dl_init(delayline *d, uint32_t samples, uint32_t region)
{
    uint32_t n = 2;
    while (n < samples + 4u)
        n <<= 1;
    d->buf = (float *)mem_alloc(n * (uint32_t)sizeof(float), region);
    if (!d->buf)
        return 0;
    d->mask = n - 1u;
    d->pos = 0;
    return 1;
}

void dl_clear(delayline *d)
{
    uint32_t i;
    for (i = 0; i <= d->mask; i++)
        d->buf[i] = 0.0f;
}

float dl_read_lin(const delayline *d, float k)
{
    int32_t i = dm_ifloor(k);
    float fr = k - (float)i;
    float a = d->buf[(d->pos - (uint32_t)i) & d->mask];
    float b = d->buf[(d->pos - (uint32_t)i - 1u) & d->mask];
    return a + fr * (b - a);
}

float dl_read_cubic(const delayline *d, float k)
{
    int32_t i = dm_ifloor(k);
    float t = k - (float)i;
    uint32_t p = d->pos - (uint32_t)i;
    float xm1 = d->buf[(p + 1u) & d->mask];
    float x0 = d->buf[p & d->mask];
    float x1 = d->buf[(p - 1u) & d->mask];
    float x2 = d->buf[(p - 2u) & d->mask];
    float c1 = 0.5f * (x1 - xm1);
    float c2 = xm1 - 2.5f * x0 + 2.0f * x1 - 0.5f * x2;
    float c3 = 0.5f * (x2 - xm1) + 1.5f * (x0 - x1);
    return ((c3 * t + c2) * t + c1) * t + x0;
}

void env_design(envf *e, float att_ms, float rel_ms, float fs)
{
    e->att = dm_tc(att_ms, fs);
    e->rel = dm_tc(rel_ms, fs);
}

float env_tick(envf *e, float x)
{
    float a = dm_fabs(x);
    e->y += (a > e->y ? e->att : e->rel) * (a - e->y);
    return e->y;
}

void adsr_set(adsr *e, float a, float d, float s, float r, float fs)
{
    if (a < 0.0005f) a = 0.0005f;
    e->a_inc = 1.0f / (a * fs);
    e->d_coef = dm_tc(d * 1000.0f * 0.25f, fs); /* ~ reaches sustain within d */
    e->s = dm_clamp(s, 0.0f, 1.0f);
    e->r_coef = dm_tc(r * 1000.0f * 0.25f, fs);
}

void adsr_gate(adsr *e, uint32_t on)
{
    if (on)
        e->stage = 1;
    else if (e->stage != 0)
        e->stage = 4;
}

float adsr_tick(adsr *e)
{
    switch (e->stage) {
    case 1:
        e->v += e->a_inc;
        if (e->v >= 1.0f) {
            e->v = 1.0f;
            e->stage = 2;
        }
        break;
    case 2:
        e->v += e->d_coef * (e->s - e->v);
        if (e->v - e->s < 1e-4f)
            e->stage = 3;
        break;
    case 3:
        e->v = e->s;
        break;
    case 4:
        e->v -= e->r_coef * e->v;
        if (e->v < 1e-5f) {
            e->v = 0.0f;
            e->stage = 0;
        }
        break;
    default:
        e->v = 0.0f;
        break;
    }
    return e->v;
}
