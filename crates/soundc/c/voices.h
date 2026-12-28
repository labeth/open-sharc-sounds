/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC */
/* The voices of an instrument (docs/sound-modules.md §4): HX_NV of them. A voice that is taken
 * while it sounds gets gate 0 for one block, then the new note; its state is never cleared. */

#define HX_QUIET_BLOCKS 150u /* 100 ms */
#define HX_STACK        16u

/* What a voice does in the next block. */
#define HX_STEADY 0u
#define HX_ATTACK 1u /* gate 0 if it was 1, then the new note */
#define HX_GLIDE  2u /* the new pitch only */

/* The number of a note, and a velocity, as MIDI counts them. */
#define HX_NUMBER(note) ((float)(int)((note) & 127u))
#define HX_VELOCITY(v)  ((float)(int)((v) * 127.0f + 0.5f))

typedef struct {
    uint32_t note, held, sustained, pend, quiet, asleep, age;
    float vel;
} hx_voice;

typedef struct {
    hx_voice m[HX_NV];
    uint32_t clock, pedal;
    uint32_t unbend; /* 1 from all notes off to the next note or bend */
#if HX_NV == 1u
    uint32_t nheld, held[HX_STACK]; /* the notes held, of which the last sounds */
    float held_vel[HX_STACK];
#endif
} hx_alloc;

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static float hx_freq(uint32_t note)
{
    return 440.0f * exp2f(((float)(int)(note & 127u) - 69.0f) * (1.0f / 12.0f));
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_start(hx_alloc *a, hx_voice *m, uint32_t note, float vel)
{
    m->note = note;
    m->vel = vel;
    m->held = 1u;
    m->sustained = 0u;
    m->pend = HX_ATTACK;
    m->age = ++a->clock;
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_release(hx_alloc *a, uint32_t note)
{
    uint32_t k;
    for (k = 0; k < HX_NV; k++) {
        hx_voice *m = &a->m[k];
        if (m->held && m->note == note) {
            m->held = 0u;
            m->sustained = a->pedal;
        }
    }
}

#if HX_NV > 1u
/* How well voice m serves a new note: one that plays the note already, then a sleeping one,
 * then a released one, then a held one; the oldest first among equals. */
/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static uint32_t hx_rank(const hx_alloc *a, const hx_voice *m, uint32_t note)
{
    uint32_t free = m->asleep && m->pend == HX_STEADY, age = (a->clock - m->age) & 0x0FFFFFFFu;
    if (m->note == note && !free)
        return 0x30000000u;
    if (free)
        return 0x20000000u + age;
    return (m->held || m->sustained ? 1u : 0x10000000u) + age;
}

/* The voice that serves a new note best. When all are held, the lowest note keeps its voice, for the
 * bass carries the chord: then the next one goes. No rank is 0, so there is always a next one. */
/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static hx_voice *hx_pick(hx_alloc *a, uint32_t note)
{
    uint32_t k, r, low = note, best = 0u, next = 1u, best_rank = 0u, next_rank = 0u;
    for (k = 0; k < HX_NV; k++) {
        r = hx_rank(a, &a->m[k], note);
        if (a->m[k].note < low)
            low = a->m[k].note;
        if (r > best_rank) {
            next = best;
            next_rank = best_rank;
            best = k;
            best_rank = r;
        } else if (r > next_rank) {
            next = k;
            next_rank = r;
        }
    }
    return &a->m[best_rank < 0x10000000u && a->m[best].note == low ? next : best];
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_note_on(hx_alloc *a, uint32_t note, float vel, uint32_t legato)
{
    (void)legato;
    hx_start(a, hx_pick(a, note), note, vel);
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_note_off(hx_alloc *a, uint32_t note, uint32_t legato)
{
    (void)legato;
    hx_release(a, note);
}
#else
/* The last held note sounds; `glide` moves the pitch without a new attack. */
/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_last_note(hx_alloc *a, uint32_t glide)
{
    hx_voice *m = &a->m[0];
    uint32_t n = a->nheld, attack = m->pend == HX_ATTACK;
    if (n == 0u)
        return;
    hx_start(a, m, a->held[n - 1u], a->held_vel[n - 1u]);
    if (glide && !attack)
        m->pend = HX_GLIDE;
}

/* Takes a note out of the held ones, where it is once at most. */
/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_unhold(hx_alloc *a, uint32_t note)
{
    uint32_t i = 0, n = a->nheld;
    while (i < n && a->held[i] != note)
        i++;
    if (i >= n)
        return;
    for (; i + 1u < n; i++) {
        a->held[i] = a->held[i + 1u];
        a->held_vel[i] = a->held_vel[i + 1u];
    }
    a->nheld = n - 1u;
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_note_on(hx_alloc *a, uint32_t note, float vel, uint32_t legato)
{
    uint32_t n, sounding = a->m[0].held || a->m[0].sustained;
    hx_unhold(a, note);
    if (a->nheld == HX_STACK)
        hx_unhold(a, a->held[0]);
    n = a->nheld < HX_STACK ? a->nheld : HX_STACK - 1u;
    a->held[n] = note;
    a->held_vel[n] = vel;
    a->nheld = n + 1u;
    hx_last_note(a, legato && sounding);
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_note_off(hx_alloc *a, uint32_t note, uint32_t legato)
{
    hx_unhold(a, note);
    if (a->nheld == 0u)
        hx_release(a, note);
    else if (a->m[0].note == note)
        hx_last_note(a, legato);
}
#endif

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_pedal(hx_alloc *a, uint32_t on)
{
    uint32_t k;
    a->pedal = on;
    if (on)
        return;
    for (k = 0; k < HX_NV; k++)
        a->m[k].sustained = 0u;
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_all_off(hx_alloc *a)
{
    uint32_t k;
#if HX_NV == 1u
    a->nheld = 0u;
#endif
    hx_pedal(a, 0u);
    for (k = 0; k < HX_NV; k++)
        a->m[k].held = 0u;
}

/* Sets the controls of a voice for this block; 1 if one changed. */
/* TRLC-LINKS: REQ-SND-615 */
static inline uint32_t hx_step(hx_voice *m, float *freq, float *gain, float *gate)
{
    if (m->pend == HX_GLIDE) {
        *freq = HX_PITCH(m->note);
        m->pend = HX_STEADY;
        return 1u;
    }
    if (*gate != 0.0f) {
        if (m->pend == HX_STEADY && (m->held || m->sustained))
            return 0u;
        *gate = 0.0f;
        return 1u;
    }
    if (m->pend == HX_STEADY)
        return 0u;
    *freq = HX_PITCH(m->note);
    *gain = HX_LEVEL(m->vel);
    *gate = 1.0f;
    m->pend = HX_STEADY;
    m->asleep = 0u;
    return 1u;
}

/* Puts a voice to sleep that was released and is silent for HX_QUIET_BLOCKS. */
/* TRLC-LINKS: REQ-SND-615 */
static inline void hx_listen(hx_voice *m, float gate, float peak)
{
    if (gate != 0.0f || m->pend != HX_STEADY || peak > 1e-5f)
        m->quiet = 0u;
    else if (++m->quiet >= HX_QUIET_BLOCKS)
        m->asleep = 1u;
}

/* Adds a voice's output to the mix and gives its peak. */
/* TRLC-LINKS: REQ-SND-615 */
static inline float hx_mix(float *RESTRICT to, const float *RESTRICT from)
{
    uint32_t i;
    float x, pk = 0.0f;
    for (i = 0; i < DSP_BLOCK; i++) {
        x = from[i];
        to[i] += x;
        pk = fmaxf(pk, fabsf(x));
    }
    return pk;
}
