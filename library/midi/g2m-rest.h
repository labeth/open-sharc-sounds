/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
 * Guitar to MIDI: a note picked while the last one still rings. */
#ifndef G2M_REST_H
#define G2M_REST_H

#include "g2m-period.h"

/* TRLC-LINKS: REQ-SND-866 */
static void rest_start(g2m *g, uint32_t m)
{
    rest *r = &g->r;
    uint32_t i;
    r->used = g->v.on != 0u && g->o.mean_break < 0.2f;
    if (r->used == 0u) return;
    history_move(g);           /* room for 24 ms before the reference moves */
    r->period = period_of(g, g->v.pitch);
    r->edge = (float)(g->end - m) - 0.002f * g->rate;
    r->n = 0u;
    r->energy[0] = 0.0f;
    r->seen.blocks = 0u;
    for (i = 0; i < LAGS; i++) r->d[i] = 0.0f;
}

/* The old note at sample `at` of the history, taken whole periods earlier, before the onset
 * (Catmull-Rom interpolation). TRLC-LINKS: REQ-SND-866 */
static float old_note(const g2m *g, uint32_t at)
{
    const rest *r = &g->r;
    float past = (float)at - r->edge;
    float pos = (float)at - r->period * (float)(1 + (int32_t)(past / r->period));
    uint32_t i = (uint32_t)pos;
    float f = pos - (float)i;
    const float *y = g->x + i - 1u;
    float a = y[0];
    float b = y[1];
    float c = y[2];
    float d = y[3];
    return b + 0.5f * f * (c - a + f * (2.0f * a - 5.0f * b + 4.0f * c - d
                                        + f * (3.0f * (b - c) + d - a)));
}

/* Appends the m newest samples less the old note. Returns 0 when the reference has run out.
 * TRLC-LINKS: REQ-SND-866 */
static int rest_add(g2m *g, uint32_t m)
{
    rest *r = &g->r;
    uint32_t first = g->end - m;
    uint32_t i;
    if (r->n + m > REST || r->edge - r->period < 4.0f) return 0;
    for (i = 0; i < m; i++) {
        float v = g->x[first + i] - old_note(g, first + i);
        r->x[r->n] = v;
        r->energy[r->n + 1u] = r->energy[r->n] + v * v;
        r->n++;
    }
    return 1;
}

/* Sum of (x[i] - x[i - t])^2 for i in [from, to). TRLC-LINKS: REQ-SND-866 */
static float diff_sum(const float *x, uint32_t t, uint32_t from, uint32_t to)
{
    float acc = 0.0f;
    uint32_t i;
    for (i = from; i < to; i++) {
        float u = x[i] - x[i - t];
        acc += u * u;
    }
    return acc;
}

/* As lags_slide, for a signal that began at the onset. TRLC-LINKS: REQ-SND-866 */
static void rest_slide(g2m *g, uint32_t m)
{
    rest *r = &g->r;
    uint32_t n1 = r->n;
    uint32_t n0 = n1 - m;
    uint32_t t;
    for (t = LAG_MIN - 1u; t <= g->lag_max && t < n1; t++) {
        uint32_t w = g->window[t];
        r->d[t] += diff_sum(r->x, t, n0 > t ? n0 : t, n1);
        if (n1 > w + t) r->d[t] -= diff_sum(r->x, t, n0 > w + t ? n0 - w : t, n1 - w);
    }
}

/* TRLC-LINKS: REQ-SND-866 */
static float rest_depth(const g2m *g, uint32_t t)
{
    const float *s = g->r.energy + g->r.n;
    int32_t w = (int32_t)g->window[t];
    int32_t lag = (int32_t)t;
    float e = s[0] - s[-w] + s[-lag] - s[-lag - w];
    return e > 1e-9f ? g->r.d[t] / e : 1.0f;
}

/* The first good dip that a whole window supports, 0 if none. TRLC-LINKS: REQ-SND-866 */
static float rest_period(const g2m *g)
{
    float y[3] = { 1.0f, 1.0f, 1.0f };
    uint32_t t;
    for (t = LAG_MIN - 1u; t <= g->lag_max && t + g->window[t] <= g->r.n; t++) {
        y[0] = y[1];
        y[1] = y[2];
        y[2] = rest_depth(g, t);
        if (y[1] < 0.12f && y[1] < y[0] && y[1] <= y[2]) return (float)t - 2.0f + dip_at(y, 1u).lag;
    }
    return 0.0f;
}

/* The new note's pitch once it has stayed for four blocks, else 0. TRLC-LINKS: REQ-SND-866 */
DSP_NOINLINE static float rest_pitch(g2m *g, uint32_t m)
{
    rest *r = &g->r;
    float per;
    float pitch;
    float up;
    if (r->used == 0u) return 0.0f;
    if (rest_add(g, m) == 0) {
        r->used = 0u;
        return 0.0f;
    }
    rest_slide(g, m);
    per = rest_period(g);
    pitch = per > 0.0f ? pitch_of(g, per) : 0.0f;
    if (stay(&r->seen, pitch) < 4u) return 0.0f;
    up = pitch - g->v.pitch;
    /* what is left of the old note itself, or a harmonic of it */
    if (absf(up) < 0.7f || harmonic(up) || up > 27.5f) return 0.0f;
    /* the rest must be a sound of its own, not the error of the continuation */
    return r->energy[r->n] > 0.05f * (float)r->n * g->o.peak * g->o.peak ? pitch : 0.0f;
}

#endif
