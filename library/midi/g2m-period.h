/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
 * Guitar to MIDI: the difference function and the period of the signal. */
#ifndef G2M_PERIOD_H
#define G2M_PERIOD_H

#include "g2m-state.h"

/* TRLC-LINKS: REQ-SND-860 */
DSP_NOINLINE static void history_move(g2m *g)
{
    uint32_t i;
    uint32_t from = g->end - KEEP;
    float base = g->energy[from];
    for (i = 0; i < KEEP; i++) {
        g->x[i] = g->x[from + i];
        g->energy[i] = g->energy[from + i] - base;
    }
    g->r.edge -= (float)from;
    g->end = KEEP;
}

/* Appends every dec-th sample; returns how many. TRLC-LINKS: REQ-SND-860 */
static uint32_t history_add(g2m *g, const float *y, uint32_t n)
{
    uint32_t i;
    uint32_t first = g->end;
    for (i = g->dec - 1u; i < n; i += g->dec) {
        g->x[g->end] = y[i];
        g->energy[g->end] = g->energy[g->end - 1u] + y[i] * y[i];
        g->end++;
    }
    return g->end - first;
}

/* Adds the m newest samples to every lag's sum and takes the oldest away.
 * TRLC-LINKS: REQ-SND-860, REQ-SND-867 */
static void lags_slide(g2m *g, uint32_t m)
{
    const float *restrict a = g->x + g->end - m;
    const uint32_t *restrict win = g->window;
    float *restrict d = g->d;
    uint32_t t;
    uint32_t i;
    uint32_t last = g->lag_max;
    for (t = LAG_MIN - 1u; t <= last; t++) {
        const float *b = a - t;
        const float *c = a - win[t];
        const float *e = c - t;
        float acc = d[t];
        for (i = 0; i < m; i++) {
            float u = a[i] - b[i];
            float v = c[i] - e[i];
            acc += (u - v) * (u + v);
        }
        d[t] = acc;
    }
}

/* Sums one lag anew, the next one in the next block. TRLC-LINKS: REQ-SND-860 */
static void lags_renew(g2m *g)
{
    uint32_t t = g->renew;
    uint32_t n = g->window[t];
    uint32_t i;
    const float *a = g->x + g->end - n;
    const float *b = a - t;
    float acc = 0.0f;
    for (i = 0; i < n; i++) {
        float u = a[i] - b[i];
        acc += u * u;
    }
    g->d[t] = acc;
    g->renew = t >= g->lag_max ? LAG_MIN - 1u : t + 1u;
}

/* TRLC-LINKS: REQ-SND-860 */
static void lags_normalise(g2m *g)
{
    const float *restrict s = g->energy + g->end - 1u;
    const uint32_t *restrict win = g->window;
    const float *restrict d = g->d;
    float *restrict nd = g->nd;
    uint32_t t;
    uint32_t last = g->lag_max;
    for (t = LAG_MIN - 1u; t <= last; t++) {
        const float *s1 = s - win[t];
        float e = s[0] - s1[0] + s[-(int32_t)t] - s1[-(int32_t)t];
        nd[t] = e > 1e-9f ? d[t] / e : 1.0f;
    }
}

typedef struct { float lag, depth; } dip;

/* The minimum near lag t, between the lags. TRLC-LINKS: REQ-SND-860 */
DSP_NOINLINE static dip dip_at(const float *y, uint32_t t)
{
    float a = y[t - 1u];
    float b = y[t];
    float c = y[t + 1u];
    float q = a - 2.0f * b + c;
    float o = q > 1e-12f ? clampf(0.5f * (a - c) / q, -0.5f, 0.5f) : 0.0f;
    dip r;
    r.lag = (float)t + o;
    r.depth = b - 0.25f * (a - c) * o;
    return r;
}

/* TRLC-LINKS: REQ-SND-860 */
static int is_dip(const float *y, uint32_t t)
{
    return y[t] < 0.4f && y[t] < y[t - 1u] && y[t] <= y[t + 1u];
}

/* The first dip nearly as deep as the deepest. Depths are taken between the lags, because a short
 * period that falls between two lags looks worse than its double. Lag 0 when nothing is under
 * `limit`. TRLC-LINKS: REQ-SND-860, REQ-SND-862 */
static dip first_dip(const float *y, uint32_t last, float limit)
{
    dip none = { 0.0f, 1.0f };
    float lo = 1.0f;
    uint32_t t;
    for (t = LAG_MIN; t < last; t++) {
        if (is_dip(y, t)) {
            float v = dip_at(y, t).depth;
            if (v < lo) lo = v;
        }
    }
    if (lo > limit) return none;
    lo = clampf((lo < 0.0f ? 0.0f : lo) * 1.6f + 0.03f, 0.0f, limit);
    for (t = LAG_MIN; t < last; t++) {
        if (is_dip(y, t)) {
            dip r = dip_at(y, t);
            if (r.depth <= lo) return r;
        }
    }
    return none;
}

/* The dip near twice a lag, lag 0 if the signal has not lasted that long.
 * TRLC-LINKS: REQ-SND-863 */
static dip double_dip(const float *y, uint32_t last, dip one)
{
    dip none = { 0.0f, 1.0f };
    uint32_t c = (uint32_t)(2.0f * one.lag + 0.5f);
    uint32_t k;
    uint32_t b = c;
    dip r;
    if (c + 2u >= last) return none;
    for (k = c - 1u; k <= c + 1u; k++)
        if (y[k] < y[b]) b = k;
    if (y[b] > y[b - 1u] || y[b] > y[b + 1u]) return none;
    r = dip_at(y, b);
    return r;
}

/* The period in decimated samples (lag 0: none) and its dip (depth 0: perfectly periodic), read
 * from the longest multiple inside the lags for a fine pitch.
 * TRLC-LINKS: REQ-SND-860, REQ-SND-863 */
DSP_NOINLINE static dip find_period(const g2m *g, float limit)
{
    dip r = first_dip(g->nd, g->lag_max, limit);
    dip far = r;
    float scale = 1.0f;
    while (far.lag > 0.0f) {
        far = double_dip(g->nd, g->lag_max, far);
        if (far.lag <= 0.0f || far.depth > r.depth + 0.05f) break;
        scale *= 0.5f;
        r.lag = far.lag * scale;
    }
    return r;
}

#endif
