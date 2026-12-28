/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * The discrete Fourier transform for C sound modules: radix 4, complex values as pairs of floats. */
#ifndef FOURIER_H
#define FOURIER_H

#include <math.h>

#include "block.h"

/* What transforms of up to `size` values (a power of two) need: the 1st, 2nd and 3rd power of the first
 * size / 4 roots of one. */
typedef struct { uint32_t size; float *turns; } fourier_plan;

/* Fills a plan; turns has room for 3 * size / 2 floats. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static fourier_plan fourier_lay_out(float *turns, uint32_t size)
{
    fourier_plan plan = {size, turns};
    for (uint32_t k = 0; k < size / 4u; k++) {
        for (uint32_t power = 1; power <= 3u; power++) {
            float angle = 6.2831853f * (float)(int32_t)(k * power) / (float)(int32_t)size;
            *turns++ = cosf(angle);
            *turns++ = sinf(angle);
        }
    }
    return plan;
}

/* How a step of the transform walks: n times four values `apart` floats from each other become four that lie
 * `run` floats apart; then x, y and the turns w go on by their own strides. */
typedef struct { int32_t n, apart, run, next_x, next_y, next_w; } walk;

/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static void step(const float *restrict x, float *restrict y, const float *restrict w, walk go)
{
    const int32_t n = go.n, apart = go.apart, run = go.run, next_w = go.next_w;
    const int32_t next_x = go.next_x - 3 * apart, next_y = go.next_y - 3 * run;
    for (int32_t i = 0; i < n; i++) {
        float ar = x[0], ai = x[1], br, bi, cr, ci, dr, di;
        float pr, pi, mr, mi, sr, si, nr, ni, er, ei, fr, fi, gr, gi;
        x += apart;
        br = x[0];
        bi = x[1];
        x += apart;
        cr = x[0];
        ci = x[1];
        x += apart;
        dr = x[0];
        di = x[1];
        x += next_x;
        pr = ar + cr;
        pi = ai + ci;
        mr = ar - cr;
        mi = ai - ci;
        sr = br + dr;
        si = bi + di;
        nr = br - dr;
        ni = bi - di;
        er = mr + ni;
        ei = mi - nr;
        fr = pr - sr;
        fi = pi - si;
        gr = mr - ni;
        gi = mi + nr;
        y[0] = pr + sr;
        y[1] = pi + si;
        y += run;
        y[0] = er * w[0] + ei * w[1];
        y[1] = ei * w[0] - er * w[1];
        y += run;
        y[0] = fr * w[2] + fi * w[3];
        y[1] = fi * w[2] - fr * w[3];
        y += run;
        y[0] = gr * w[4] + gi * w[5];
        y[1] = gi * w[4] - gr * w[5];
        y += next_y;
        w += next_w;
    }
}

/* The last step where the size is no power of four: sums and differences of values `apart` floats apart. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static void halves(const float *restrict x, float *restrict y, uint32_t apart, uint32_t n)
{
    for (uint32_t i = 0; i < n; i++) {
        float a = x[i], b = x[apart + i];
        y[i] = a + b;
        y[apart + i] = a - b;
    }
}

/* A transform under way: n complex values, n a power of two up to the plan's size, and as much room. Each
 * pass is done in `parts` (1 or 2) of equal work. A pass makes `many` groups of `run` butterflies and takes
 * every `turn`-th float of the plan's roots. */
typedef struct { float *x, *y; uint32_t n, parts, run, part, many, turn; } fourier_job;

/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static fourier_job fourier_begin(const fourier_plan *plan, float *x, float *room, uint32_t n)
{
    return (fourier_job){x, room, n, 1u, 1u, 0u, n / 4u, 6u * (plan->size / n)};
}

/* The part of a pass that is due. The loop with the most rounds is the inner one, and the one that is cut. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static void fourier_part(const fourier_job *job, const fourier_plan *plan)
{
    const uint32_t cut = job->parts - 1u, quarter = job->n / 4u, run = job->run, turn = job->turn;
    const uint32_t many = job->many >> cut, few = run >> cut;
    const int32_t apart = 2 * (int32_t)quarter, far = 2 * (int32_t)run, next_w = (int32_t)(turn * run);
    const float *x = job->x;
    float *y = job->y;
    if (job->many == 0u) {
        const uint32_t from = job->part * job->n >> cut;
        halves(x + from, y + from, job->n, job->n >> cut);
    } else if (run < job->many) {
        const uint32_t from = 2u * run * many * job->part;
        for (uint32_t k = 0; k < run; k++)
            step(x + from + 2u * k, y + 4u * from + 2u * k, plan->turns + turn * run * many * job->part,
                 (walk){(int32_t)many, apart, far, far, 4 * far, next_w});
    } else {
        const uint32_t from = 2u * few * job->part;
        for (uint32_t k = 0; k < quarter; k += run)
            step(x + from + 2u * k, y + from + 8u * k, plan->turns + turn * k, (walk){(int32_t)few, apart, far, 2, 2, 0});
    }
}

/* One part of a pass of the discrete Fourier transform, in Stockham's order, which needs no sorting. Returns 1
 * when it was the last: the result is in job->x then. */
/* TRLC-LINKS: REQ-SND-833, REQ-SND-836 */
static uint32_t fourier_pass(fourier_job *job, const fourier_plan *plan)
{
    float *x = job->x;
    fourier_part(job, plan);
    if (++job->part < job->parts)
        return 0;
    job->part = 0;
    job->x = job->y;
    job->y = x;
    job->run *= 4u;
    job->many /= 4u;
    return job->run > job->n / 2u;
}

#endif
