/* A gain that sends a note when its input passes 0.5. */
/* declare helix_class "midi";
 * declare author "open-helixlt";
 * declare license "GPL-3.0-or-later";
 * declare events "note_on";
 * declare emits "note_on"; */
#include "block.h"
#include "scale.h"

typedef struct {
    float gain;
    uint32_t above, notes;
} gain_state;

static int gain_init(void *s)
{
    (void)s;
    return 1;
}

static void gain_param(void *s, uint32_t i, float v)
{
    if (i == 0u)
        ((gain_state *)s)->gain = v;
}

static void gain_event(void *s, uint32_t kind, const uint32_t *a, uint32_t n)
{
    if (kind == EV_NOTE_ON && n == 2u)
        ((gain_state *)s)->notes += a[0];
}

static void gain_process(void *st, float *const *in, float *const *out, uint32_t n)
{
    gain_state *s = (gain_state *)st;
    uint32_t i, note[2] = {60u, 0u}, above = in[0][0] > 0.5f;
    for (i = 0; i < n; i++)
        out[0][i] = scale(in[0][i], s->gain);
    note[1] = f2u(1.0f);
    if (above && !s->above)
        (void)mod_emit_event(EV_NOTE_ON, note, 2u);
    s->above = above;
}

static const blk_param gain_params[] = {{0.0f, 2.0f, 1.0f, PF_SMOOTH}};
const blk_class module_class = {0u, 1u, 1u, 1u, gain_params, sizeof(gain_state),
                                gain_init, gain_param, gain_process, gain_event, 0, 0};
