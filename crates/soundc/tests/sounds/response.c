/* Reads LOADED words of an impulse response in every block and does EMPTY steps of work without one: a
 * module whose work is in none of the engine's kernels. */
/* declare helix_class "cab";
 * declare author "open-helixlt";
 * declare license "GPL-3.0-or-later";
 * declare helix_ir_samples "3000"; */
#include "block.h"

#define LOADED 1u
#define EMPTY 1u

typedef struct {
    uint32_t id;
} response_state;

static int response_init(void *s)
{
    (void)s;
    return 1;
}

static void response_param(void *s, uint32_t i, float v)
{
    (void)i;
    ((response_state *)s)->id = (uint32_t)v;
}

static void response_process(void *st, float *const *in, float *const *out, uint32_t n)
{
    uint32_t i, words, id = ((response_state *)st)->id;
    const float *h = mod_resource(id, RES_IR, &words);
    float sum = 1.0f;
    for (i = 0; i < (h ? LOADED : EMPTY); i++) {
        uint32_t at = (id + i) % 1024u;
        sum = 0.5f * sum + (h && at < words ? h[at] : 0.5f);
    }
    for (i = 0; i < n; i++)
        out[0][i] = in[0][i] * sum;
}

static const blk_param response_params[] = {{0.0f, 65535.0f, 0.0f, PF_INT | PF_IR}};
const blk_class module_class = {0u, 1u, 1u, 1u, response_params, sizeof(response_state),
                                response_init, response_param, response_process, 0, 0, 0};
