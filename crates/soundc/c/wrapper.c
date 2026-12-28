/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC */
/* The engine's block class around the programs. The tables hx_voice_at, hx_effect_at, hx_ctrls and
 * hx_key_map, the functions hx_tables, hx_memory, hx_clear_next and hx_read_meters, and the HX_
 * constants are generated (src/wrap.rs). An array or a control is a member of the state, or its place
 * is in a constant table, so that soundc can prove every access (docs/sound-modules.md §6). */

/* ---- set-up ---- */

#if HX_CLEARS
/* Clears the external arrays of the state (not the tables with contents) in steps; the output is
 * silent until done. */
/* TRLC-LINKS: REQ-SND-625 */
HX_COLD static int hx_idle(void *st)
{
    hx_state *s = (hx_state *)st;
    uint32_t left = HX_CLEAR_WORDS;
    while (s->clearing && left >= HX_PIECE)
        left -= hx_clear_next(s);
    return s->clearing != 0u;
}
#endif

/* Clears tails and stops the voices; the parameters stay. */
/* TRLC-LINKS: REQ-SND-625 */
HX_COLD static void hx_reset(void *st)
{
    hx_state *s = (hx_state *)st;
    uint32_t k;
    for (k = 0; k < HX_NV; k++) {
        instanceClearmd(&s->v[k]);
#if HX_VOICES
        s->a.m[k].pend = HX_STEADY;
        s->a.m[k].asleep = 1u;
        *HX_GATE(s, k) = 0.0f;
#endif
    }
#if HX_VOICES
    hx_all_off(&s->a);
#endif
    s->dirty = HX_ALL;
#if HX_FX
    instanceClearfx(&s->e);
    s->fx_dirty = 1u;
#endif
#if HX_CLEARS
    s->clear_at = 0u;
    s->clearing = 1u;
    if (HX_EXT_WORDS <= HX_CLEAR_WORDS && hx_idle(st))
        (void)hx_idle(st); /* (a call stops less than a piece short of its words) */
#endif
}

/* TRLC-LINKS: REQ-SND-614 */
HX_COLD static int hx_init(void *st)
{
    static uint32_t ready; /* the tables, shared by all nodes of this module */
    hx_state *s = (hx_state *)st;
    uint32_t k;
    if (!ready && !hx_tables())
        return 0;
    ready = 1u;
    if (!hx_memory(s))
        return 0;
    for (k = 0; k < HX_NV; k++) {
        instanceConstantsmd(&s->v[k], DSP_FS);
        instanceResetUserInterfacemd(&s->v[k]);
    }
#if HX_FX
    instanceConstantsfx(&s->e, DSP_FS);
    instanceResetUserInterfacefx(&s->e);
#endif
    hx_reset(st);
    s->clearing = 0u; /* the memory is new, so zero */
    return 1;
}

/* ---- controls ---- */

/* Writes control c: in every voice, in the effect, or in both. Its place is looked up, which costs the
 * same for each control; the values of a constant table are known to soundc's check. */
/* TRLC-LINKS: REQ-SND-612 */
HX_COLD static void hx_write(hx_state *s, uint32_t c, float x)
{
#if HX_CONTROLS
    uint32_t k, at;
    if (c >= HX_CONTROLS)
        return;
    at = hx_voice_at[c];
    if (at != HX_NOWHERE) {
        for (k = 0; k < HX_NV; k++)
            ((float *)&s->v[k])[at] = x;
        s->dirty = HX_ALL;
    }
#if HX_FX
    at = hx_effect_at[c];
    if (at != HX_NOWHERE) {
        ((float *)&s->e)[at] = x;
        s->fx_dirty = 1u;
    }
#endif
#else
    (void)s, (void)c, (void)x;
#endif
}

/* The first HX_PARAMS controls are the parameters. */
/* TRLC-LINKS: REQ-SND-612 */
HX_COLD static void hx_param(void *st, uint32_t i, float v)
{
    if (i < HX_PARAMS)
        hx_write((hx_state *)st, i, v);
}

#if HX_CTRLS
/* TRLC-LINKS: REQ-SND-617 */
HX_COLD static void hx_control(hx_state *s, uint32_t number, float x)
{
    uint32_t k;
    for (k = 0; k < HX_CTRLS; k++)
        if (hx_ctrls[k].number == number)
            hx_write(s, hx_ctrls[k].control, hx_ctrls[k].min + x * hx_ctrls[k].range);
}
#endif

#if HX_VOICES
#if HX_BEND_FACTOR
#define HX_BENT(semitones) exp2f((semitones) * (1.0f / 12.0f))
#else
#define HX_BENT(semitones) (semitones)
#endif

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_bend(hx_state *s, float semitones)
{
    hx_write(s, HX_BEND, fmaxf(HX_BEND_MIN, fminf(HX_BEND_MAX, HX_BENT(semitones))));
    s->a.unbend = 0u;
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_voice_event(hx_state *s, uint32_t kind, const uint32_t *a)
{
    uint32_t legato = HX_LEGATO(s) != 0.0f;
    if (kind == EV_NOTE_ON && a[0] < 128u) {
        /* Who bent the voices before EV_ALL_OFF may be gone; what still fades keeps its pitch until now. */
        if (s->a.unbend)
            hx_bend(s, 0.0f);
        hx_note_on(&s->a, a[0], hf01(a[1]), legato);
    }
    if (kind == EV_NOTE_OFF)
        hx_note_off(&s->a, a[0], legato);
    if (kind == EV_CONTROL && a[0] == CTL_SUSTAIN)
        hx_pedal(&s->a, hf01(a[1]) >= 0.5f);
    if (kind == EV_BEND)
        hx_bend(s, hf(a[0]));
    if (kind == EV_ALL_OFF) {
        hx_all_off(&s->a);
        s->a.unbend = 1u;
    }
}
#endif

#if HX_KEYS
/* TRLC-LINKS: REQ-SND-616 */
HX_COLD static void hx_strike(hx_state *s, uint32_t note, float vel)
{
    uint32_t k;
    for (k = 0; k < HX_KEY_MAP; k++) {
        if (hx_key_map[k].note == note) {
            s->keys[hx_key_map[k].key] = vel;
            s->keys_on = 1u;
        }
    }
}

/* A struck key's control is the velocity for one block, then 0. */
/* TRLC-LINKS: REQ-SND-616 */
HX_COLD static void hx_keys(hx_state *s)
{
    uint32_t k;
    float now;
    s->keys_on = 0u;
    for (k = 0; k < HX_KEYS; k++) {
        now = s->struck[k];
        if (now == 0.0f && s->keys[k] == 0.0f)
            continue;
        now = now == 0.0f ? s->keys[k] : 0.0f;
        s->keys[k] = now == 0.0f ? s->keys[k] : 0.0f;
        s->struck[k] = now;
        hx_write(s, HX_KEY0 + k, now);
        s->keys_on = 1u;
    }
}
#endif

#if HX_EVENTS
/* The operands an event kind has (kinds this block does not take: 5). */
/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static uint32_t hx_operands(uint32_t kind)
{
    if (kind == EV_NOTE_ON || kind == EV_CONTROL)
        return 2u;
    if (kind == EV_NOTE_OFF || kind == EV_BEND)
        return 1u;
    return kind == EV_ALL_OFF ? 0u : 5u;
}

/* TRLC-LINKS: REQ-SND-615 */
HX_COLD static void hx_event(void *st, uint32_t kind, const uint32_t *a, uint32_t n)
{
    if (n < hx_operands(kind) || hx_operands(kind) > 2u)
        return;
#if HX_CTRLS
    if (kind == EV_CONTROL)
        hx_control((hx_state *)st, a[0], hf01(a[1]));
#endif
#if HX_VOICES
    hx_voice_event((hx_state *)st, kind, a);
#endif
#if HX_KEYS
    if (kind == EV_NOTE_ON)
        hx_strike((hx_state *)st, a[0], hf01(a[1]));
#endif
}
#endif

/* ---- audio ---- */

#if HX_METERS
/* TRLC-LINKS: REQ-SND-618 */
static void hx_meters(const hx_state *s)
{
    float v[HX_METERS];
    hx_read_meters(s, v);
    mod_meters(v, HX_METERS);
}
#endif

/* Runs program k with its new controls. */
/* TRLC-LINKS: REQ-SND-610 */
static inline void hx_compute(hx_state *s, uint32_t k, float *const *in, float *const *out)
{
    if (s->dirty & 1u << k) {
        HX_SPREAD(s, k);
        controlmd(&s->v[k]);
        s->dirty &= ~(1u << k);
    }
    computemd(&s->v[k], (int)DSP_BLOCK, (float **)in, (float **)out);
}

#if HX_VOICES
/* The sum of the voices. */
/* TRLC-LINKS: REQ-SND-615 */
static void hx_voices(hx_state *s, float *const *in, float *const *out)
{
    float one[HX_VOICE_OUT][DSP_BLOCK], *to[HX_VOICE_OUT], peak;
    uint32_t i, k;
    hx_silence(out, HX_VOICE_OUT);
    for (i = 0; i < HX_VOICE_OUT; i++)
        to[i] = one[i];
    for (k = 0; k < HX_NV; k++) {
        hx_voice *m = &s->a.m[k];
        s->dirty |= hx_step(m, HX_FREQ(s, k), HX_GAIN(s, k), HX_GATE(s, k)) << k;
        if (m->asleep)
            continue;
        hx_compute(s, k, in, to);
        peak = 0.0f;
        for (i = 0; i < HX_VOICE_OUT; i++)
            peak = fmaxf(peak, hx_mix(out[i], one[i]));
        hx_listen(m, *HX_GATE(s, k), peak);
    }
}
#endif

#if HX_FX
/* The voices through the effect; one voice channel feeds all of its inputs, and an effect with one
 * input gets the sum of two. */
/* TRLC-LINKS: REQ-SND-619 */
static void hx_with_effect(hx_state *s, float *const *in, float *const *out)
{
    float mix[HX_VOICE_OUT][DSP_BLOCK], *to[HX_VOICE_OUT], *from[HX_FX_IN > 0u ? HX_FX_IN : 1u];
    uint32_t i;
    for (i = 0; i < HX_VOICE_OUT; i++)
        to[i] = mix[i];
    for (i = 0; i < HX_FX_IN; i++)
        from[i] = mix[HX_VOICE_OUT == 1u ? 0u : i];
    hx_voices(s, in, to);
#if HX_VOICE_OUT == 2u && HX_FX_IN == 1u
    for (i = 0; i < DSP_BLOCK; i++)
        mix[0][i] += mix[1][i];
#endif
    if (s->fx_dirty) {
        controlfx(&s->e);
        s->fx_dirty = 0u;
    }
    computefx(&s->e, (int)DSP_BLOCK, from, (float **)out);
}
#endif

/* TRLC-LINKS: REQ-SND-610 */
static void hx_process(void *st, float *const *in, float *const *out, uint32_t n)
{
    hx_state *s = (hx_state *)st;
    (void)n;
#if HX_CLEARS
    if (s->clearing) {
        hx_silence(out, HX_OUT);
        return;
    }
#endif
#if HX_KEYS
    if (s->keys_on)
        hx_keys(s);
#endif
#if HX_FX
    hx_with_effect(s, in, out);
#elif HX_VOICES
    hx_voices(s, in, out);
#else
    hx_compute(s, 0u, in, out);
#endif
#if HX_TO_STEREO
    for (n = 0; n < DSP_BLOCK; n++)
        out[1][n] = out[0][n];
#endif
#if HX_METERS
    hx_meters(s);
#endif
}

const blk_class module_class = {
    0u, HX_IN, HX_OUT, HX_PARAMS, HX_PARAM_TABLE, sizeof(hx_state),
    hx_init, hx_param, hx_process,
#if HX_EVENTS
    hx_event,
#else
    0,
#endif
    hx_reset,
#if HX_CLEARS
    hx_idle,
#else
    0,
#endif
};
