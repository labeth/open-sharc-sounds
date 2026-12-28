/* SPDX-License-Identifier: GPL-3.0-or-later
 * Build-host versions of the drum kernels (drm_kern.h). The SHARC build uses asm/drm_kern.s;
 * every expression here follows the assembly's operation order so both round alike.
 */
#include "drm_kern.h"

typedef int drm_kern_translation_unit;

#ifdef DSP_HOST

void dk_osc(dk_osc_a *a)
{
    float ph = a->ph, penv = a->penv, amp = a->amp, f, u, t2, s;
    uint32_t i;
    for (i = 0; i < a->n; i++) {
        f = a->ib * penv;
        f = f + a->inc;
        ph = ph + f;
        if (ph >= 1.0f)
            ph = ph - 1.0f;
        penv = penv * a->pdec;
        u = ph * 4.0f;
        u = u - 1.0f;
        if (u > 1.0f)
            u = 2.0f - u;
        t2 = u * u;
        t2 = t2 * 0.5f;
        t2 = 1.5f - t2;
        s = u * t2;
        s = s * amp;
        s = s * a->gain;
        a->out[i] = a->out[i] + s;
        amp = amp * a->adec;
    }
    a->ph = ph;
    a->penv = penv;
    a->amp = amp;
}

void dk_noise(dk_noise_a *a)
{
    uint32_t r = *a->rng, i;
    float env = a->env, s;
    for (i = 0; i < a->n; i++) {
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        s = (float)(int32_t)r;
        s = s * 4.65661287e-10f;
        s = s * env;
        s = s * a->gain;
        a->out[i] = a->out[i] + s;
        env = env * a->dec;
    }
    *a->rng = r;
    a->env = env;
}

void dk_envmix(dk_env_a *a)
{
    float env = a->env, s;
    uint32_t i;
    for (i = 0; i < a->n; i++) {
        s = a->src[i] * env;
        s = s * a->gain;
        a->out[i] = a->out[i] + s;
        env = env * a->dec;
    }
    a->env = env;
}

void dk_bq(dk_bq_a *a)
{
    biquad *f = a->f;
    float z1 = f->z1, z2 = f->z2, x, y, t;
    uint32_t i;
    for (i = 0; i < a->n; i++) {
        x = a->x[i];
        y = f->b0 * x;
        y = y + z1;
        z1 = f->b1 * x;
        t = f->a1 * y;
        z1 = z1 - t;
        z1 = z1 + z2;
        z2 = f->b2 * x;
        t = f->a2 * y;
        z2 = z2 - t;
        a->y[i] = y;
    }
    f->z1 = z1;
    f->z2 = z2;
}

void dk_squares(dk_sq_a *a)
{
    uint32_t k, i;
    for (k = 0; k < a->k; k++) {
        float ph = a->ph[k], inc = a->inc[k];
        for (i = 0; i < a->n; i++) {
            ph = ph + inc;
            if (ph >= 1.0f)
                ph = ph - 1.0f;
            a->out[i] = a->out[i] + (ph < 0.5f ? a->scale : -a->scale);
        }
        a->ph[k] = ph;
    }
}

void dk_pan(dk_pan_a *a)
{
    uint32_t i;
    for (i = 0; i < a->n; i++) {
        a->L[i] = a->L[i] + a->src[i] * a->gl;
        a->R[i] = a->R[i] + a->src[i] * a->gr;
    }
}

void dk_zero(float *p, uint32_t n)
{
    uint32_t i;
    for (i = 0; i < n; i++)
        p[i] = 0.0f;
}

#endif
