/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
 * Guitar to MIDI: onsets, the decisions and the notes that go out. */
#ifndef G2M_NOTES_H
#define G2M_NOTES_H

#include "g2m-rest.h"

/* ---- notes out ---- */

/* TRLC-LINKS: REQ-SND-860 */
static void send(uint32_t kind, uint32_t a0, uint32_t a1)
{
    uint32_t a[2];
    a[0] = a0;
    a[1] = a1;
    (void)mod_emit_event(kind, a, 2u);
}

/* TRLC-LINKS: REQ-SND-879 */
DSP_NOINLINE static void note_off(g2m *g)
{
    if (g->v.on != 0u) send(EV_NOTE_OFF, g->v.on - 1u, 0u);
    g->v.on = 0u;
}

/* 40 dB of playing range below the level that `Sensitivity` calls loud, bent towards 0.75 by a low
 * `Dynamics`. TRLC-LINKS: REQ-SND-864 */
static float velocity(const g2m *g, float peak)
{
    float db = 6.0206f * log2_(peak + 1e-6f);
    float v = clampf(1.0f + (db + 4.0f + 24.0f * (g->p[P_SENS] - 0.5f)) * (1.0f / 40.0f), 0.0f, 1.0f);
    float least = g->p[P_SOFTEST] < 0.01f ? 0.01f : g->p[P_SOFTEST];
    v = 0.75f + (v - 0.75f) * (g->p[P_DYNAMICS] * 1.6667f);
    return clampf(v, least, 1.0f);
}

/* TRLC-LINKS: REQ-SND-863 */
DSP_NOINLINE static void bend_to(g2m *g, float semitones)
{
    if (absf(semitones - g->v.bent) > 0.01f) {
        g->v.bent = semitones;
        send(EV_BEND, f2u(semitones), 0u);
    }
}

/* TRLC-LINKS: REQ-SND-860, REQ-SND-864 */
DSP_NOINLINE static void note_on(g2m *g, float pitch, float peak)
{
    note *v = &g->v;
    float n = (float)(int32_t)(pitch + 0.5f);
    float midi = clampf(n + 12.0f * g->p[P_OCTAVE], 0.0f, 127.0f);
    note_off(g);
    v->base = n;
    v->pitch = pitch;
    v->peak = peak;
    v->blocks = 0u;
    v->lost = 0u;
    v->jump.blocks = 0u;
    v->on = (uint32_t)midi + 1u;
    bend_to(g, g->p[P_PITCH] > 1.5f ? pitch - n : 0.0f);
    send(EV_NOTE_ON, v->on - 1u, f2u(velocity(g, peak)));
}

/* ---- a string that is stopped, or a new note ---- */

/* The loudest of `n` pairs of blocks, the last of them `back` pairs ago. TRLC-LINKS: REQ-SND-889 */
static float loudest(const g2m *g, uint32_t back, uint32_t n)
{
    float top = 0.0f;
    uint32_t i;
    for (i = 0u; i < n; i++) {
        float v = g->in.past[((g->tick - 1u) / 2u + 2u * PAST - back - i) % PAST];
        if (v > top) top = v;
    }
    return top;
}

/* How many pairs of blocks a look at the level has to last for a tone of `pitch`. TRLC-LINKS: REQ-SND-889 */
static uint32_t span_of(const g2m *g, float pitch)
{
    return (uint32_t)clampf(SPAN * period_of(g, pitch) * (float)g->dec * (1.0f / DSP_BLOCK), 3.0f, 32.0f);
}

/* The level has risen by 5 dB over the quietest moment of the last 60 ms. Each look lasts as long as the
 * lower of the two notes needs: in less than a period of the note before, the quiet part of its waveform
 * would pass for a gap. Rounded to the nearest pair it never
 * would, but then repeated notes come up to 6 ms later. TRLC-LINKS: REQ-SND-889 */
static int out_of_a_gap(const g2m *g, uint32_t span)
{
    uint32_t before = g->v.on != 0u ? span_of(g, g->v.pitch) : 0u;
    float now;
    uint32_t back;
    if (before > span) span = before;
    now = loudest(g, 0u, span);
    for (back = span; back < GAP; back += 2u)
        if (loudest(g, back, span) < RISEN * now) return 1;
    return 0;
}

/* The onset came from a pick: it is loud against the playing of the last seconds, and brings treble. A
 * finger that comes down on a string, or leaves it, does neither. TRLC-LINKS: REQ-SND-889 */
static int picked(const g2m *g, float peak)
{
    const onset *o = &g->o;
    float loud = log2_((peak + 1e-6f) / (g->in.loud + 1e-6f));
    float treble = log2_((o->treble + 1e-6f) / (o->old_treble + 1e-6f));
    return loud + TREBLE * clampf(treble, -1.7f, 3.3f) > PICKED;
}

/* The least energy that `n` samples in a row have from 2 ms before the onset on, against as many of
 * the old note. TRLC-LINKS: REQ-SND-878 */
static float least_kept(const g2m *g, uint32_t n)
{
    uint32_t period = (uint32_t)period_of(g, g->v.pitch);
    uint32_t back = (g->o.since + 1u) * (DSP_BLOCK / g->dec) + 24u;
    const float *e = g->energy + g->end - back;
    float least = 1e9f;
    uint32_t i;
    if (back + period >= g->end) return 0.0f;
    for (i = 0u; i + n < back; i++) {
        float kept = e[i + n] - e[i];
        if (kept < least) least = kept;
    }
    return least * (float)period / ((float)n * (e[0] - e[-(int32_t)period] + 1e-12f));
}

/* A hammer-on or a pull-off: a pick first stops the string and then sounds much louder than what was
 * left of it. Where the two are alike it is a pick: a note too many disturbs less than one that is
 * missing. TRLC-LINKS: REQ-SND-878 */
static int slurred(const g2m *g)
{
    uint32_t period = (uint32_t)period_of(g, g->v.pitch);
    return g->v.on != 0u && g->o.peak < SLUR_RISE * g->o.before
        && least_kept(g, period) > SLUR_KEEPS
        && least_kept(g, period / 4u + 2u) > SLUR_QUARTER;
}

/* The onset before was cut short by this one, which has the same pitch and came without a pick: one note whose start
 * is uneven. TRLC-LINKS: REQ-SND-869, REQ-SND-889 */
static int goes_on(const g2m *g, float pitch)
{
    return g->q.cut != 0u && g->o.broken != 0u && absf(pitch - g->q.pitch) < 0.7f;
}

/* A note goes out at once when it was picked out of a gap, or with `Joined` at 1. Otherwise its level has
 * to stay first: for 20 ms after a slur and on a bass, there only until 50 ms after the onset, because its notes
 * are found late; else for 32 ms, which with the time to find its pitch is longer than the tone of most
 * fingers before the pick. TRLC-LINKS: REQ-SND-861, REQ-SND-889 */
DSP_NOINLINE static void propose(g2m *g, float pitch, float peak)
{
    doubt *q = &g->q;
    q->span = span_of(g, pitch);
    q->left = 0u;
    if (g->p[P_JOINED] > 0.5f || goes_on(g, pitch) || (picked(g, peak) && out_of_a_gap(g, q->span))) {
        note_on(g, pitch, peak);
    } else {
        q->wait = g->dec == 8u || slurred(g) ? CHECK : LONG_CHECK;
        q->left = q->wait;
        if (g->dec == 8u && g->o.armed != 0u && g->o.since + q->wait > SETTLED)
            q->left = g->o.since < SETTLED ? SETTLED - g->o.since : 1u;
        q->pitch = pitch;
        q->top = loudest(g, 0u, q->span + BEFORE);
    }
    q->cut = 0u;
}

/* The doubtful note is sent when its time is over, or the string is found to be stopped.
 * TRLC-LINKS: REQ-SND-889 */
static void doubt_run(g2m *g)
{
    doubt *q = &g->q;
    float now = loudest(g, 0u, q->span);
    if (now > q->top) q->top = now;
    q->left--;
    if (now < (q->wait - q->left > CHECK ? STAYS_LONG : STAYS) * q->top) {
        q->left = 0u;
        note_off(g);
    } else if (q->left == 0u) {
        note_on(g, q->pitch, q->top);
    }
}

/* The next note comes before the time is over: only a slur has then sounded long enough.
 * TRLC-LINKS: REQ-SND-861, REQ-SND-889 */
static void doubt_end(g2m *g)
{
    doubt *q = &g->q;
    if (q->left != 0u && q->wait == CHECK && q->left <= CHECK - CHECKED) note_on(g, q->pitch, q->top);
    q->cut = q->left != 0u && q->wait == LONG_CHECK;
    q->left = 0u;
}

/* ---- onsets ---- */

/* The multiple of a period under 90 samples nearest to a whole number: it needs the least
 * interpolation. TRLC-LINKS: REQ-SND-861 */
static float whole_multiple(float period)
{
    float best = 1.0f;
    float use = period;
    float f = period;
    do {
        float e = absf(f - (float)(uint32_t)(f + 0.5f));
        if (e < best - 0.03f) {
            best = e;
            use = f;
        }
        f += period;
    } while (f < 90.0f);
    return use;
}

/* How much of the newest samples does not repeat the sounding note's last period (0 none .. 2): a
 * new pick, a hammer-on or a damping hand breaks the period at once. The reference is at least the
 * note's mean energy: a quiet part of the waveform is no reason.
 * TRLC-LINKS: REQ-SND-861 */
DSP_NOINLINE static float period_error(const g2m *g, uint32_t m)
{
    float use = whole_multiple(period_of(g, g->v.pitch));
    uint32_t t = (uint32_t)use;
    uint32_t n = m * 3u;
    uint32_t i;
    float f = use - (float)t;
    float a = 0.0f;
    float b = 1e-9f;
    const float *x = g->x + g->end - n;
    const float *y = x - t;
    const float *s = g->energy + g->end - 1u;
    float mean = (s[0] - s[-(int32_t)(t + n)]) * (float)n / (float)(t + n);
    for (i = 0; i < n; i++) {
        float p = y[i] + f * (y[(int32_t)i - 1] - y[i]);
        float u = x[i] - p;
        a += u * u;
        b += p * p;
    }
    return a / (mean > b ? mean : b);
}

/* TRLC-LINKS: REQ-SND-861, REQ-SND-865 */
static uint32_t onset_kind(g2m *g, uint32_t m)
{
    const front *f = &g->in;
    onset *o = &g->o;
    float gate = gate_level(g);
    uint32_t kind = ONSET_NONE;
    if (f->pick > 2.2f * f->pick_env + 0.12f * gate && f->level > 0.25f * gate) kind = ONSET_PICK;
    if (f->level > 1.6f * f->level_env + 0.5f * gate) kind = ONSET_PICK;
    if (g->v.on != 0u && o->armed == 0u) {
        float e = period_error(g, m);
        if (kind == ONSET_NONE && o->since > 60u && e > 0.12f && e > 4.0f * o->mean_break)
            kind = ONSET_BREAK;
        o->mean_break += 0.05f * ((e > 0.5f ? 0.5f : e) - o->mean_break);
    }
    return kind;
}

/* Level just before this block. A bass string's period is longer than the short history: there the
 * envelope tells it. TRLC-LINKS: REQ-SND-861, REQ-SND-868 */
static float level_before(const front *f, uint32_t tick, int bass)
{
    float p = bass ? f->level_env : 0.0f;
    uint32_t i;
    for (i = 1u; i < RECENT; i++) {
        float v = f->recent[(tick + i) % RECENT];
        if (v > p) p = v;
    }
    return p;
}

/* Looks for an onset in this block and follows the levels. TRLC-LINKS: REQ-SND-861 */
static void onset_run(g2m *g, uint32_t m)
{
    onset *o = &g->o;
    front *f = &g->in;
    uint32_t kind = onset_kind(g, m);
    int rises = f->pick > 1.3f * f->pick_env + 0.06f * gate_level(g);
    if (o->since < 100000u) o->since++;
    if (kind != ONSET_NONE && o->since > (o->armed != 0u ? 45u : 30u)) {
        doubt_end(g);
        o->armed = 1u;
        o->since = 0u;
        o->peak = 0.0f;
        o->treble = 0.0f;
        o->old_treble = f->pick_env;
        o->seen.blocks = 0u;
        o->broken = kind == ONSET_BREAK;
        o->rise = NO_RISE;
        o->before = level_before(f, g->tick, g->dec == 8u);
        rest_start(g, m);
    }
    if (kind == ONSET_PICK) o->broken = 0u;
    if (rises) o->rise = o->since;
    if (f->pick > o->treble) o->treble = f->pick;
    front_levels(f, g->tick);
    if (f->level > o->peak) o->peak = f->level;
}

/* ---- decisions ---- */

/* The normalised difference at a period given in samples. TRLC-LINKS: REQ-SND-862 */
static float depth_near(const g2m *g, float period)
{
    uint32_t t = (uint32_t)(period + 0.5f);
    const float *y = g->nd;
    if (t <= LAG_MIN || t >= g->lag_max) return 1.0f;
    if (y[t - 1u] < y[t]) t--;
    else if (y[t + 1u] < y[t]) t++;
    return dip_at(y, t).depth;
}

/* Octaves (twelfths, double octaves) up or down from the sounding note while its own period still
 * fits are that note with a strong or weak harmonic, unless it was picked.
 * TRLC-LINKS: REQ-SND-862 */
static float hold_octave(const g2m *g, float pitch)
{
    if (pitch <= 0.0f || g->v.on == 0u) return pitch;
    if (g->o.armed != 0u && g->o.broken == 0u) return pitch;
    if (harmonic(absf(pitch - g->v.pitch)) && depth_near(g, period_of(g, g->v.pitch)) < 0.1f)
        return g->v.pitch;
    return pitch;
}

/* The energy of what the old note, going on in phase, does not explain, against that of the input since
 * the onset; 1 when it is not known. TRLC-LINKS: REQ-SND-869, REQ-SND-889 */
static float unexplained(const g2m *g)
{
    const rest *r = &g->r;
    const float *s = g->energy + g->end - 1u;
    if (r->used == 0u || r->n < 60u || r->n >= g->end) return 1.0f;
    return r->energy[r->n] / (s[0] - s[-(int32_t)r->n] + 1e-12f);
}

/* An octave, a twelfth or a double octave without a pick is a harmonic of the sounding note, and a string
 * that has sounded for half a second and stirs is no new note, unless it is a slur. The same note was not
 * picked again when it goes on in phase, or has no rise of level or treble and no new phase, where the
 * difference is larger than the input itself. On a low string the level seems to rise within a period, so
 * the phase comes first. TRLC-LINKS: REQ-SND-869, REQ-SND-889 */
static int not_again(const g2m *g, float pitch)
{
    const onset *o = &g->o;
    float off = absf(pitch - g->v.pitch);
    if (o->broken == 0u || g->v.on == 0u) return 0;
    if (harmonic(off) || (g->v.blocks > OLD && o->peak < 0.5f * g->in.loud && slurred(g) == 0)) return 1;
    if (off >= 0.7f) return 0;
    if (o->peak < 0.25f * g->v.peak || unexplained(g) < IN_PHASE) return 1;
    return o->peak < 1.1f * o->before && o->rise == NO_RISE
        && (unexplained(g) < 1.6f || o->peak < 0.7f * o->before);
}

/* Blocks for which a pitch must stay before it is believed. TRLC-LINKS: REQ-SND-861, REQ-SND-865 */
static uint32_t patience(const onset *o, float depth)
{
    if (o->broken != 0u && o->peak < 0.4f * o->before) return 24u;   /* a hand touches the string */
    return depth < 0.04f ? 3u : 5u;
}

/* A note on, or with slurs a bend when the string was not picked. TRLC-LINKS: REQ-SND-860, REQ-SND-878 */
static void begin(g2m *g, float pitch)
{
    if (g->p[P_LEGATO] > 0.5f && slurred(g)) {
        g->v.pitch = pitch;
        bend_to(g, pitch - g->v.base);
    } else {
        propose(g, pitch, g->o.peak);
    }
}

/* The first periods give a pitch that still moves, and at its present step it is another note 9 ms later.
 * TRLC-LINKS: REQ-SND-862, REQ-SND-868 */
static int heads_elsewhere(float pitch, float step)
{
    return (int32_t)(pitch + 0.5f) != (int32_t)(pitch + HEADS_FOR * step + 0.5f);
}

/* An onset waits for its pitch. TRLC-LINKS: REQ-SND-861, REQ-SND-865, REQ-SND-866 */
static void onset_wait(g2m *g, float pitch, dip per, uint32_t m)
{
    onset *o = &g->o;
    float step = pitch - o->seen.pitch;
    uint32_t seen = stay(&o->seen, pitch);
    float under;
    o->peak *= 0.985f;
    /* dies at once: muted, or still the pick; very soft: handling, not playing */
    if (g->in.now < 0.45f * o->peak || o->peak < HANDLING * g->in.loud) o->seen.blocks = seen = 0u;
    under = rest_pitch(g, m);
    if (seen >= patience(o, per.depth) && not_again(g, pitch)) {
        if (o->since > 24u) o->armed = 0u;         /* 16 ms: time to see a new phase */
        return;
    }
    if (under > 0.0f && (pitch <= 0.0f || absf(pitch - g->v.pitch) < 0.5f)) {
        propose(g, under, o->peak);
        g->q.top = loudest(g, 0u, g->q.span);      /* the string that rang before may have been louder */
        o->armed = 0u;
    } else if (seen >= patience(o, per.depth)
               && (float)(o->since * DSP_BLOCK) > 1.25f * per.lag * (float)g->dec
               && (o->since >= DEAD || heads_elsewhere(pitch, step) == 0)) {
        begin(g, pitch);
        o->armed = 0u;
    } else if (o->since > DEAD) {                  /* 60 ms without a pitch: a dead note */
        o->armed = 0u;
        note_off(g);
    }
}

/* A note that grew without an onset (volume swell, very soft touch). TRLC-LINKS: REQ-SND-860, REQ-SND-865 */
static void silent_run(g2m *g, float pitch, float depth)
{
    streak *s = &g->o.seen;
    float least = 2.0f * gate_level(g);
    if (HANDLING * g->in.loud > least) least = HANDLING * g->in.loud;
    if (stay(s, depth < 0.05f ? pitch : 0.0f) >= 24u && g->in.fall > least)
        propose(g, pitch, g->in.fall);
}

/* TRLC-LINKS: REQ-SND-879 */
static int has_ended(g2m *g, float pitch)
{
    float open = 1.0f - g->p[P_HOLD];
    float level = g->in.fall;
    g->v.lost = pitch > 0.0f ? 0u : g->v.lost + 1u;
    return level < gate_level(g) * (0.3f + 0.7f * open)
        || level < g->v.peak * (0.002f + 0.05f * open)
        || g->v.lost > 15u * g->dec;               /* 40 or 80 ms without a period: damped */
}

/* A step of the pitch within 32 ms that has settled: the next fret, not a bend.
 * TRLC-LINKS: REQ-SND-878 */
static int stepped(const g2m *g, float pitch)
{
    const note *v = &g->v;
    float then = v->trail[(g->tick + 1u) % TRAIL];
    float mid = v->trail[(g->tick + TRAIL - 8u) % TRAIL];
    return v->blocks > TRAIL && then > 0.0f && mid > 0.0f
        && absf(pitch - then) > 0.8f && absf(pitch - mid) < 0.06f
        && (int32_t)(pitch + 0.5f) != (int32_t)(v->base + 0.5f);
}

/* `Bends`: a finger's natural error, under 15 cents, stays out and fades in up to 30.
 * TRLC-LINKS: REQ-SND-863 */
static float quiet_centre(float bend)
{
    float a = absf(bend);
    float cut = a <= 0.15f ? a : a < 0.3f ? 0.3f - a : 0.0f;
    return bend < 0.0f ? bend + cut : bend - cut;
}

/* The pitch moves a little: follow it. TRLC-LINKS: REQ-SND-863 */
static void follow(g2m *g, float pitch)
{
    note *v = &g->v;
    v->pitch += 0.35f * (pitch - v->pitch);
    v->jump.blocks = 0u;
    if (g->p[P_PITCH] > 1.5f) bend_to(g, v->pitch - v->base);
    else if (g->p[P_PITCH] > 0.5f) bend_to(g, quiet_centre(v->pitch - v->base));
}

/* The pitch jumps without an onset: a new note, or the same one bent there. An octave is more
 * likely a doubtful period than a hammer-on and waits longer. TRLC-LINKS: REQ-SND-878 */
static void leap(g2m *g, float pitch, int faint)
{
    note *v = &g->v;
    float up = absf(pitch - v->pitch);
    uint32_t need = absf(up - 12.0f) < 1.0f || up > 18.0f ? 40u : 8u;
    if (stay(&v->jump, pitch) < need) return;
    v->jump.blocks = 0u;
    if (g->p[P_LEGATO] > 0.5f) {
        v->pitch = pitch;
        bend_to(g, pitch - v->base);
    } else if (faint == 0) {
        propose(g, pitch, g->in.fall);
    }
}

/* A note sounds. TRLC-LINKS: REQ-SND-863, REQ-SND-878, REQ-SND-879 */
static void note_run(g2m *g, float pitch)
{
    note *v = &g->v;
    int faint;                                     /* a dying string that slides away */
    v->blocks++;
    v->peak = falling(v->peak, g->in.fall, 0.9992f);
    faint = g->in.fall < 0.25f * v->peak;
    if (has_ended(g, pitch)) {
        note_off(g);
        g->o.seen.blocks = 0u;
    } else if (pitch > 0.0f) {
        if (g->p[P_LEGATO] < 0.5f && faint == 0 && stepped(g, pitch)) propose(g, pitch, g->in.fall);
        else if (absf(pitch - v->pitch) < 0.6f) follow(g, pitch);
        else leap(g, pitch, faint);
    }
}

#endif
