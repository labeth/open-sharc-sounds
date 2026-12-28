/* A sound for the whole unit: DSP 1 doubles the input on one of two channels, DSP 2 adds a tenth of that
 * channel to the other and has much more state. */
/* declare helix_class "utility";
 * declare author "open-helixlt";
 * declare license "GPL-3.0-or-later";
 * declare helix_size "unit"; */
#include "block.h"

#if helix_part
#define WORDS 6000u
#else
#define WORDS 1u
#endif

typedef struct {
    float gain, state[WORDS];
} pair;

static int init(void *s)
{
    return s != 0;
}

static void param(void *s, uint32_t i, float v)
{
    if (i == 0u)
        ((pair *)s)->gain = v;
}

static void process(void *st, float *const *in, float *const *out, uint32_t n)
{
    pair *s = (pair *)st;
    uint32_t i;
    for (i = 0; i < n; i++) {
#if helix_part
        s->state[i] = 0.1f * in[1][i];
        out[0][i] = s->gain * (in[0][i] + s->state[i]);
#else
        out[0][i] = in[0][i];
        out[1][i] = 2.0f * in[0][i];
#endif
    }
}

static const blk_param params[] = {{0.0f, 2.0f, 1.0f, PF_SMOOTH}};
const blk_class module_class = {
    .n_in = 1u + helix_part,
    .n_out = 2u - helix_part,
    .n_params = 1u,
    .params = params,
    .state_size = sizeof(pair),
    .init = init,
    .param = param,
    .process = process,
};
