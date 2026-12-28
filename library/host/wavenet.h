/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-STUDIO */
/* The neural amplifier that the engine offers to modules (mod_nam_* of block.h), for the page of the studio: a
 * WaveNet of NAM's kind (docs/formats.md section 4) in blocks. The page hands it over as plain numbers, checked
 * (studio/src/lib/amp.ts): the gains before and behind it, the number of layer arrays; for each array its inputs,
 * head outputs, channels, whether its head has a bias, the number of its layers and their dilations; then the
 * weights in the order of NAM, which is the order in which a block needs them.
 *
 * tanh is the fraction of the unit's kernels (TANH_WN_C of crates/sound-ref/src/act.rs) with an exact division. */
#ifndef WAVENET_H
#define WAVENET_H

#include <math.h>
#include <stdint.h>
#include <stdlib.h>

#include "block.h"

#define WN_KERNEL 3u
#define WN_CHANNELS 16u /* the most that a layer has */
#define WN_ARRAYS 4u
#define WN_LAYERS 64u
#define WN_AHEAD (32u * DSP_BLOCK) /* samples behind a history, before it is moved to the front */

typedef float wn_lines[WN_CHANNELS][DSP_BLOCK];
/* What a layer has heard: a line of `span` old samples and WN_AHEAD new ones for each channel. */
typedef struct { uint32_t dilation, span, at; float *line; } wn_layer;
typedef struct { uint32_t inputs, heads, channels, bias, layers; wn_layer *layer; } wn_array;
typedef struct {
    float before, behind; /* gains */
    uint32_t arrays, ready, fade_in;
    wn_array array[WN_ARRAYS];
    wn_layer layer[WN_LAYERS];
    const float *weights;
} wavenet;

/* TRLC-LINKS: REQ-SND-787 */
static float wn_tanh(float v)
{
    const float x = fmaxf(-5.0f, fminf(5.0f, v)), x2 = x * x;
    const float p = (0.0006549544f * x2 + 0.1017233f) * x2 + 0.99981006f;
    const float q = (0.012639262f * x2 + 0.4345041f) * x2 + 1.0f;
    return x * p / q;
}
/* From the first to the last, so that `to` may lie before `from` in the same line. */
/* TRLC-LINKS: REQ-SND-787 */
static void wn_copy(float *to, const float *from, uint32_t n)
{
    for (uint32_t t = 0; t < n; t++) to[t] = from[t];
}
/* TRLC-LINKS: REQ-SND-787 */
static void wn_copy_lines(wn_lines to, wn_lines from)
{
    for (uint32_t c = 0; c < WN_CHANNELS; c++) wn_copy(to[c], from[c], DSP_BLOCK);
}
/* y += g x, over a block. */
/* TRLC-LINKS: REQ-SND-787 */
static void wn_add(float *restrict y, const float *restrict x, float g)
{
    for (uint32_t t = 0; t < DSP_BLOCK; t++) y[t] += g * x[t];
}
/* Each of `rows` lines of y gets the sum of the lines of x by the weights at w; the weights behind them. */
/* TRLC-LINKS: REQ-SND-787 */
static const float *wn_mix(const float *w, wn_lines y, uint32_t rows, wn_lines x, uint32_t cols)
{
    for (uint32_t o = 0; o < rows; o++)
        for (uint32_t i = 0; i < cols; i++) wn_add(y[o], x[i], *w++);
    return w;
}
/* TRLC-LINKS: REQ-SND-787 */
static const float *wn_bias(const float *w, wn_lines y, uint32_t rows)
{
    for (uint32_t o = 0; o < rows; o++, w++)
        for (uint32_t t = 0; t < DSP_BLOCK; t++) y[o][t] += *w;
    return w;
}

/* Where channel c of the block that a layer hears now lies in its history. */
/* TRLC-LINKS: REQ-SND-787 */
static float *wn_now(const wn_layer *l, uint32_t c)
{
    return l->line + c * (l->span + WN_AHEAD) + l->at;
}
/* Room for the next block: when the history is full, its end moves to its front. */
/* TRLC-LINKS: REQ-SND-787 */
static void wn_hear(wn_layer *l, wn_lines x, uint32_t channels)
{
    const uint32_t full = l->at + DSP_BLOCK > l->span + WN_AHEAD;
    for (uint32_t c = 0; full && c < channels; c++)
        wn_copy(wn_now(l, c) - l->at, wn_now(l, c) - l->span, l->span);
    if (full) l->at = l->span;
    for (uint32_t c = 0; c < channels; c++) wn_copy(wn_now(l, c), x[c], DSP_BLOCK);
}
/* The dilated convolution of a layer, its oldest tap first. */
/* TRLC-LINKS: REQ-SND-787 */
static const float *wn_convolve(const float *w, wn_lines z, const wn_layer *l, uint32_t channels)
{
    for (uint32_t o = 0; o < channels; o++)
        for (uint32_t i = 0; i < channels; i++)
            for (uint32_t k = WN_KERNEL; k-- > 0;) wn_add(z[o], wn_now(l, i) - k * l->dilation, *w++);
    return w;
}
/* One layer: x is its input and becomes its output, and the head gets its share. */
/* TRLC-LINKS: REQ-SND-787 */
static const float *wn_play_layer(const float *w, wn_layer *l, uint32_t channels, wn_lines line[3])
{
    enum { X, HEAD, INPUT };
    wn_lines z = {{0}};
    wn_hear(l, line[X], channels);
    w = wn_convolve(w, z, l, channels);
    w = wn_bias(w, z, channels);
    w = wn_mix(w, z, channels, line[INPUT], 1u);
    for (uint32_t c = 0; c < channels; c++)
        for (uint32_t t = 0; t < DSP_BLOCK; t++) line[HEAD][c][t] += z[c][t] = wn_tanh(z[c][t]);
    l->at += DSP_BLOCK;
    w = wn_mix(w, line[X], channels, z, channels);
    return wn_bias(w, line[X], channels);
}
/* One block through the model. */
/* TRLC-LINKS: REQ-SND-787 */
static void wn_play(wavenet *n, const float *x, float *y)
{
    wn_lines line[3] = {{{0}}}; /* what goes from layer to layer, the head, and the input */
    const float *w = n->weights;
    for (uint32_t t = 0; t < DSP_BLOCK; t++) line[0][0][t] = line[2][0][t] = n->before * x[t];
    for (wn_array *a = n->array; a < n->array + n->arrays; a++) {
        wn_lines first = {{0}}, head = {{0}};
        w = wn_mix(w, first, a->channels, line[0], a->inputs);
        wn_copy_lines(line[0], first);
        for (uint32_t k = 0; k < a->layers; k++) w = wn_play_layer(w, &a->layer[k], a->channels, line);
        w = wn_mix(w, head, a->heads, line[1], a->channels);
        if (a->bias) w = wn_bias(w, head, a->heads);
        wn_copy_lines(line[1], head);
    }
    for (uint32_t t = 0; t < DSP_BLOCK; t++) y[t] = n->behind * *w * line[1][0][t];
}

/* Histories for the layers of an array, whose dilations are at d; 0 without memory. */
/* TRLC-LINKS: REQ-SND-787 */
static int wn_take_lines(const wn_array *a, const float *d)
{
    int all = 1;
    for (uint32_t k = 0; k < a->layers; k++) {
        const uint32_t dilation = (uint32_t)d[k], span = dilation * (WN_KERNEL - 1u);
        free(a->layer[k].line);
        a->layer[k] = (wn_layer){dilation, span, span, calloc(a->channels * (span + WN_AHEAD), sizeof(float))};
        all = all && a->layer[k].line;
    }
    return all;
}
/* The model at `item`; it has heard silence for as long as it remembers. 0 without memory. */
/* TRLC-LINKS: REQ-SND-787 */
static int wn_load(wavenet *n, const float *item)
{
    static const float silence[DSP_BLOCK];
    float y[DSP_BLOCK];
    const float *d = item + 3;
    wn_layer *layer = n->layer;
    uint32_t heard = 0;
    n->before = item[0];
    n->behind = item[1];
    n->arrays = (uint32_t)item[2];
    n->ready = 0;
    for (wn_array *a = n->array; a < n->array + n->arrays; a++) {
        *a = (wn_array){(uint32_t)d[0], (uint32_t)d[1], (uint32_t)d[2], (uint32_t)d[3], (uint32_t)d[4], layer};
        if (!wn_take_lines(a, d + 5)) return 0;
        for (uint32_t k = 0; k < a->layers; k++) heard += layer[k].span;
        d += 5u + a->layers;
        layer += a->layers;
    }
    n->weights = d;
    for (uint32_t t = 0; t < heard; t += DSP_BLOCK) wn_play(n, silence, y);
    n->fade_in = 1;
    return (int)(n->ready = 1);
}

static wavenet amp;

/* TRLC-LINKS: REQ-SND-787 */
void *mod_nam_new(void)
{
    amp.ready = 0;
    return &amp;
}
/* TRLC-LINKS: REQ-SND-787 */
uint32_t mod_nam_load(void *h, uint32_t id)
{
    uint32_t words = 0;
    const float *item = mod_resource(id, RES_MODEL, &words);
    wavenet *n = h;
    n->ready = 0;
    return item && wn_load(n, item);
}
/* Without a model a copy; the first block of one fades in. */
/* TRLC-LINKS: REQ-SND-787 */
void mod_nam_run(void *h, const float *x, float *y)
{
    wavenet *n = h;
    if (!n->ready) {
        wn_copy(y, x, DSP_BLOCK);
        return;
    }
    wn_play(n, x, y);
    for (uint32_t t = 0; n->fade_in && t < DSP_BLOCK; t++) y[t] *= (float)(t + 1u) / (float)DSP_BLOCK;
    n->fade_in = 0;
}

#endif
