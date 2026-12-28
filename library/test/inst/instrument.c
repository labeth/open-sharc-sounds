/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * All voices of an instrument on the PC, played by the allocator that soundc puts into its module (voices.h).
 * HX_NV is the number of voices. For instrument.py. */
#include <stdint.h>
#include "host.c"
#define RESTRICT __restrict__
#define HX_COLD
#define DSP_BLOCK 32u
/* (what soundc writes for the controls freq and gain) */
#define HX_PITCH(note) hx_freq(note)
#define HX_LEVEL(v)    (v)
#include "voices.h"

enum { NOTE_ON = 1, NOTE_OFF, CONTROL = 4, ALL_OFF };
#define SUSTAIN 64

typedef struct {
    snd *voice[HX_NV];
    controls ui[HX_NV];
    float *freq[HX_NV], *gain[HX_NV], *gate[HX_NV];
    float unused; /* takes the pitch or the velocity of a sound that has no control for it */
    hx_alloc play;
} instrument;

/* The value behind a label of one voice. TRLC-LINKS: REQ-SND-886 */
float *instrument_zone(instrument *s, int voice, const char *label)
{
    controls *c = &s->ui[voice];
    int i;
    for (i = 0; i < c->n; i++)
        if (strcmp(c->label[i], label) == 0) return c->zone[i];
    return NULL;
}

/* What the allocator sets in a voice. TRLC-LINKS: REQ-SND-886 */
static float *played(instrument *s, int voice, const char *label)
{
    float *zone = instrument_zone(s, voice, label);
    return zone != NULL ? zone : &s->unused;
}

/* TRLC-LINKS: REQ-SND-886 */
void instrument_free(instrument *s)
{
    int k;
    if (s == NULL) return;
    for (k = 0; k < (int)HX_NV; k++) sound_free(s->voice[k]);
    free(s);
}

/* TRLC-LINKS: REQ-SND-886 */
instrument *instrument_new(void)
{
    instrument *s = calloc(1, sizeof *s);
    int k;
    for (k = 0; s != NULL && k < (int)HX_NV; k++) {
        s->voice[k] = sound_new(&s->ui[k]);
        if (s->voice[k] == NULL) {
            instrument_free(s);
            return NULL;
        }
        s->freq[k] = played(s, k, "freq");
        s->gain[k] = played(s, k, "gain");
        s->gate[k] = played(s, k, "gate");
        s->play.m[k].asleep = 1u;
    }
    return s;
}

/* TRLC-LINKS: REQ-SND-886 */
void instrument_event(instrument *s, int kind, int a, float value)
{
    const float *tied = instrument_zone(s, 0, "legato");
    uint32_t legato = tied != NULL && *tied != 0.0f;
    if (kind == NOTE_ON) hx_note_on(&s->play, (uint32_t)a, value, legato);
    if (kind == NOTE_OFF) hx_note_off(&s->play, (uint32_t)a, legato);
    if (kind == CONTROL && a == SUSTAIN) hx_pedal(&s->play, value >= 0.5f);
    if (kind == ALL_OFF) hx_all_off(&s->play);
}

/* One block of one voice, added to both sides. TRLC-LINKS: REQ-SND-886 */
static void voice_run(instrument *s, int k, float *l, float *r)
{
    float x[2][BLOCK] = { { 0.0f } };
    float *out[2] = { x[0], x[1] };
    hx_voice *m = &s->play.m[k];
    int sides = getNumOutputssnd(s->voice[k]);
    float peak;
    (void)hx_step(m, s->freq[k], s->gain[k], s->gate[k]);
    if (m->asleep) return;
    computesnd(s->voice[k], BLOCK, NULL, out);
    peak = hx_mix(l, x[0]);
    hx_listen(m, *s->gate[k], fmaxf(peak, hx_mix(r, x[sides - 1])));
}

/* Runs whole blocks; out holds the left side and then the right one, n samples each.
 * TRLC-LINKS: REQ-SND-886 */
void instrument_run(instrument *s, float *out, int n)
{
    int at;
    int k;
    memset(out, 0, 2u * (size_t)n * sizeof *out);
    for (at = 0; at + BLOCK <= n; at += BLOCK)
        for (k = 0; k < (int)HX_NV; k++) voice_run(s, k, out + at, out + n + at);
}
