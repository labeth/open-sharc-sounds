/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * The voice allocation of c/voices.h under any order of notes, on a computer with sanitizers
 * (scripts/c-check.sh): built with HX_NV 1 and 4. */
#include "block.h"
#include <assert.h>

#ifndef HX_NV
#define HX_NV 4u
#endif

#include "../../c/prelude.h"
/* (what soundc writes for the controls freq and gain) */
#define HX_PITCH(note) hx_freq(note)
#define HX_LEVEL(v)    (v)
#include "../../c/voices.h"

#define STEPS 200000u

typedef struct {
    float freq, gain, gate;
} controls;

static uint32_t seed = 1u;

/* TRLC-LINKS: REQ-SND-615 */
static uint32_t draw(uint32_t n)
{
    seed = seed * 1664525u + 1013904223u;
    return (seed >> 16) % n;
}

/* The voices play one block of silence. */
/* TRLC-LINKS: REQ-SND-615 */
static void block(hx_alloc *a, controls *c)
{
    const float in[DSP_BLOCK] = {0.0f};
    float out[DSP_BLOCK] = {0.0f};
    uint32_t k;
    for (k = 0; k < HX_NV; k++) {
        (void)hx_step(&a->m[k], &c[k].freq, &c[k].gain, &c[k].gate);
        hx_listen(&a->m[k], c[k].gate, hx_mix(out, in));
        assert(c[k].gate == 0.0f || c[k].gain > 0.0f);
    }
}

/* TRLC-LINKS: REQ-SND-615 */
static void random_event(hx_alloc *a)
{
    uint32_t note = 36u + draw(24u), what = draw(8u);
    if (what < 4u)
        hx_note_on(a, note, 0.5f, draw(2u));
    else if (what < 7u)
        hx_note_off(a, note, draw(2u));
    else
        hx_pedal(a, draw(2u));
#if HX_NV == 1u
    assert(a->nheld <= HX_STACK);
#endif
}

/* TRLC-LINKS: REQ-SND-615 */
static void silence(hx_alloc *a, controls *c)
{
    uint32_t k;
    hx_all_off(a);
    for (k = 0; k < HX_QUIET_BLOCKS + 4u; k++)
        block(a, c);
    for (k = 0; k < HX_NV; k++)
        assert(c[k].gate == 0.0f && a->m[k].asleep);
}

#if HX_NV > 1u
/* Whether a note is held by a voice. */
/* TRLC-LINKS: REQ-SND-615 */
static uint32_t is_held(const hx_alloc *a, uint32_t note)
{
    uint32_t k = 0;
    while (k < HX_NV && !(a->m[k].note == note && (a->m[k].held || a->m[k].sustained)))
        k++;
    return k < HX_NV;
}

/* Of more notes than voices the bass stays, wherever it came and by key or pedal, and beside it the
 * last ones; a lower note takes its place. */
/* TRLC-LINKS: REQ-SND-615 */
static void the_bass_stays(uint32_t place, uint32_t pedal)
{
    static const hx_alloc empty;
    hx_alloc a = empty;
    uint32_t k;
    hx_pedal(&a, pedal);
    for (k = 0; k < 3u * HX_NV; k++) {
        uint32_t note = k == place ? 36u : 60u + k;
        hx_note_on(&a, note, 0.5f, 0u);
        if (pedal)
            hx_note_off(&a, note, 0u);
    }
    assert(is_held(&a, 36u));
    for (k = 2u * HX_NV + 1u; k < 3u * HX_NV; k++)
        assert(is_held(&a, 60u + k));
    hx_note_on(&a, 35u, 0.5f, 0u);
    for (k = 0; k < HX_NV; k++)
        hx_note_on(&a, 80u + k, 0.5f, 0u);
    assert(is_held(&a, 35u) && !is_held(&a, 36u));
}
#endif

/* The engine's, for hx_silence. */
void mem_zero(void *p, uint32_t words)
{
    float *x = p;
    while (words-- > 0u)
        x[words] = 0.0f;
}

/* TRLC-LINKS: REQ-SND-625 */
static void silent_outputs(void)
{
    float a[DSP_BLOCK], b[DSP_BLOCK], *const out[2] = {a, b};
    uint32_t i;
    for (i = 0; i < DSP_BLOCK; i++)
        a[i] = b[i] = 1.0f;
    hx_silence(out, 2u);
    for (i = 0; i < DSP_BLOCK; i++)
        assert(a[i] == 0.0f && b[i] == 0.0f);
}

/* TRLC-LINKS: REQ-SND-615 */
int main(void)
{
    static hx_alloc a;
    static controls c[HX_NV];
    uint32_t i;
    silent_outputs();
#if HX_NV > 1u
    for (i = 0; i < 2u * HX_NV; i++)
        the_bass_stays(i, i & 1u);
    for (i = 0; i < 2u * HX_NV; i++)
        the_bass_stays(i, ~i & 1u);
#endif
    for (i = 0; i < STEPS; i++) {
        random_event(&a);
        if (draw(3u) == 0u)
            block(&a, c);
        if (draw(1000u) == 0u)
            silence(&a, c);
    }
    silence(&a, c);
    hx_note_on(&a, 69u, 1.0f, 0u);
    block(&a, c);
    for (i = 0; i < HX_NV && c[i].gate == 0.0f; i++)
        ;
    assert(i < HX_NV && fabsf(c[i].freq - 440.0f) < 0.01f);
    return 0;
}
