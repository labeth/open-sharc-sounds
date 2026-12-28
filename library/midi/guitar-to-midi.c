/* SPDX-License-Identifier: GPL-3.0-or-later
 * ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI
 * Guitar to MIDI, monophonic.
 *
 * declare name "Guitar to MIDI";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Plays any instrument from a guitar or bass, one note at a time. Unfinished: about 14 extra notes for 100 played in scales on an electric guitar; in music with chords about every third note starts wrong";
 * declare helix_class "midi";
 * declare helix_unfinished "1";
 * declare helix_module "org.openhelix.midi.guitar_to_midi";
 * declare tags "guitar to midi,pitch,bass,controller";
 * declare helix_test "level=-201:-20";  (silent as long as Thru is at 0)
 * declare events "all_off";
 * declare emits "note_on, note_off, bend";
 *
 * 1 in, 1 out (the input, at the level of `Thru`); the notes go out by mod_emit_event.
 *
 * Method. The input is low-passed and decimated to 12 kHz (guitar) or 6 kHz (bass). For every lag
 * tau the module keeps the normalised difference
 *     d(tau) = sum (x[n] - x[n - tau])^2 / sum (x[n]^2 + x[n - tau]^2)
 * over the last W(tau) samples (de Cheveigne & Kawahara, "YIN", JASA 2002; the normalisation of
 * McLeod & Wyvill, "A smarter way to find pitch", ICMC 2005: d = 1 - NSDF). The window is
 * proportional to the lag, so each pitch is found as early as its own period allows: about
 * tau + W(tau) after the onset at the latest, 6 ms for the open high E and 22 ms for the low E. The
 * least possible for any method is a little over one period (Derrien, DAFx 2014; Fonseca &
 * Tavares, RITA 2020). The sums are updated recursively, one new and one old term per lag and
 * sample, and one lag per block is summed anew so that rounding cannot build up.
 *
 * Onsets come from the pick's treble, from jumps of the level and from breaks in the period of the
 * sounding note. A pitch step without an onset is a hammer-on, a pull-off or a slide; a slow
 * change is a bend. A note picked while another still rings is found in the rest that is left when
 * the ringing note is continued from its last periods and subtracted.
 */
#include "block.h"
#include "g2m-front.h"
#include "g2m-notes.h"

static const blk_param params[P_COUNT] = {
    { 0.0f, 1.0f, 0.5f, 0u },                /* Sensitivity */
    { 0.0f, 1.0f, 0.0f, PF_INT },            /* Range: guitar, bass */
    { 0.0f, 1.0f, 0.6f, 0u },                /* Dynamics */
    { 0.0f, 2.0f, 1.0f, PF_INT },            /* Pitch: steps, bends, everything */
    { -3.0f, 3.0f, 0.0f, PF_INT },           /* Octave */
    { 0.0f, 1.0f, 0.0f, PF_SMOOTH },         /* Thru */
    { 0.0f, 1.0f, 0.0f, PF_INT },            /* Legato: new notes, slur */
    { 0.0f, 1.0f, 0.0f, PF_INT },            /* Joined: checked, at once */
    { 0.0f, 1.0f, 0.5f, 0u },                /* Hold */
    { 0.0f, 1.0f, 0.1f, 0u },                /* Softest */
    { 0.0f, 1.0f, 0.5f, 0u },                /* Speed */
    { 430.0f, 450.0f, 440.0f, 0u },          /* Tuning */
};

/* The window of a lag: 0.85 of it (`Speed` 0.5), at least 36 samples (3 ms at 12 kHz). Every twentieth is a whole
 * number, and the unit and a PC come out a hair beside it. The lengths have steps of 0.002: half a step more keeps
 * them off the border.
 * TRLC-LINKS: REQ-SND-861 */
static uint32_t window_of(float speed, uint32_t lag)
{
    uint32_t v = (uint32_t)((float)lag * (1.15f - 0.6f * speed) + 0.001f) + 14u;
    return v < 36u ? 36u : v;
}

/* Clears the history and sets the range's filters and lags. TRLC-LINKS: REQ-SND-860, REQ-SND-868 */
static void setup(g2m *g)
{
    int bass = g->p[P_RANGE] > 0.5f;
    uint32_t i;
    biquad_set(&g->in.hp, bass ? c_hp25 : c_hp60);
    biquad_set(&g->in.lp1, bass ? c_lpb1 : c_lpg1);
    biquad_set(&g->in.lp2, bass ? c_lpb2 : c_lpg2);
    biquad_set(&g->in.treble, c_hf);
    g->in.pick_keep = bass ? 0.99f : 0.975f;
    g->in.level_keep = bass ? 0.9925f : 0.985f;
    g->in.fall_keep = bass ? 0.982f : 0.965f;
    g->dec = bass ? 8u : 4u;
    g->lag_max = bass ? LAG_BASS : LAG_GUIT;
    g->rate = DSP_FS_F / (float)g->dec;
    for (i = 0; i < HISTORY; i++) {
        g->x[i] = 0.0f;
        g->energy[i] = 0.0f;
    }
    for (i = 0; i < LAGS; i++) {
        g->d[i] = 0.0f;
        g->nd[i] = 1.0f;
        g->window[i] = window_of(g->p[P_SPEED], i);
    }
    g->end = KEEP;
    g->renew = LAG_MIN;
    g->o.armed = 0u;
    g->r.used = 0u;
    g->q.left = 0u;
}

/* TRLC-LINKS: REQ-SND-860 */
static int init(void *st)
{
    g2m *g = st;
    uint32_t i;
    for (i = 0; i < P_COUNT; i++) g->p[i] = params[i].def;
    setup(g);
    return 1;
}

/* TRLC-LINKS: REQ-SND-860 */
static void process(void *st, float *const *in, float *const *out, uint32_t n)
{
    g2m *g = st;
    float y[DSP_BLOCK];
    float thru = g->p[P_THRU];
    float pitch;
    uint32_t i;
    uint32_t m;
    dip per;

    front_filter(&g->in, in[0], y, n);
    for (i = 0; i < n; i++) out[0][i] = in[0][i] * thru;
    if (g->end + n > HISTORY) history_move(g);
    m = history_add(g, y, n);
    lags_slide(g, m);
    lags_renew(g);
    lags_normalise(g);
    onset_run(g, m);

    per = find_period(g, g->o.armed != 0u ? 0.16f : 0.25f);
    pitch = per.lag > 0.0f && g->in.fall > gate_level(g) ? pitch_of(g, per.lag) : 0.0f;
    pitch = hold_octave(g, pitch);
    g->tick++;
    g->v.trail[g->tick % TRAIL] = pitch;
    if (g->o.armed != 0u) onset_wait(g, pitch, per, m);
    else if (g->q.left != 0u) doubt_run(g);
    else if (g->v.on == 0u) silent_run(g, pitch, per.depth);
    else note_run(g, pitch);
}

/* TRLC-LINKS: REQ-SND-860 */
static void param(void *st, uint32_t idx, float v)
{
    g2m *g = st;
    int restart = (idx == P_RANGE || idx == P_SPEED) && v != g->p[idx];
    g->p[idx] = v;
    if (restart) {
        note_off(g);
        setup(g);
    }
}

/* TRLC-LINKS: REQ-SND-860 */
static void reset(void *st)
{
    note_off(st);
    setup(st);
}

/* TRLC-LINKS: REQ-SND-860 */
static void event(void *st, uint32_t kind, const uint32_t *a, uint32_t n)
{
    (void)a;
    (void)n;
    if (kind == EV_ALL_OFF) note_off(st);
}

const blk_class module_class = {
    .n_in = 1u,
    .n_out = 1u,
    .n_params = P_COUNT,
    .params = params,
    .state_size = sizeof(g2m),
    .init = init,
    .param = param,
    .process = process,
    .event = event,
    .reset = reset,
};
