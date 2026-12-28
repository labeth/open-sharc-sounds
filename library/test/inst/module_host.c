/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Runs a C sound module (MODULE_C) on the PC, as a shared library for module.py. */
#include <stdlib.h>
#include <string.h>
#ifdef __SSE__
#include <xmmintrin.h>
#endif
#include MODULE_C

/* The engine's services that the modules use. TRLC-LINKS: REQ-SND-880 */
void mem_zero(void *p, uint32_t words) { memset(p, 0, words * 4u); }

/* TRLC-LINKS: REQ-SND-880 */
float hf01(uint32_t u)
{
    float x = u2f(u);
    return x >= 1.0f ? (isfinite(x) ? 1.0f : 0.0f) : (x > 0.0f ? x : 0.0f);
}

/* TRLC-LINKS: REQ-SND-880 */
void *module_new(void)
{
    void *st = calloc(1, module_class.state_size);
    uint32_t i;
    if (st == NULL || !module_class.init(st)) return NULL;
    for (i = 0; i < module_class.n_params; i++) module_class.param(st, i, module_class.params[i].def);
    return st;
}

/* TRLC-LINKS: REQ-SND-880 */
void module_free(void *st) { free(st); }

/* A twin that goes on from the same state. TRLC-LINKS: REQ-SND-882 */
void *module_twin(const void *st)
{
    void *twin = malloc(module_class.state_size);
    if (twin != NULL) memcpy(twin, st, module_class.state_size);
    return twin;
}

/* TRLC-LINKS: REQ-SND-880 */
void module_param(void *st, uint32_t i, float v) { module_class.param(st, i, v); }

/* TRLC-LINKS: REQ-SND-881 */
void module_event(void *st, uint32_t kind, uint32_t a, float v)
{
    uint32_t x[2];
    x[0] = a;
    memcpy(&x[1], &v, 4);
    module_class.event(st, kind, x, 2);
}

/* Words of state on the unit, where a word is an addressable unit. TRLC-LINKS: REQ-SND-884 */
uint32_t module_words(void) { return module_class.state_size / 4u; }

/* Blocks of stereo; in and out hold the channels one after another. TRLC-LINKS: REQ-SND-880 */
void module_run(void *st, float *in, float *out, uint32_t n)
{
    uint32_t t;
#ifdef __SSE__
    _MM_SET_FLUSH_ZERO_MODE(_MM_FLUSH_ZERO_ON); /* as the DSP does */
#endif
    for (t = 0; t + DSP_BLOCK <= n; t += DSP_BLOCK) {
        float *ip[2] = { in + t, in + n + t };
        float *op[2] = { out + t, out + n + t };
        module_class.process(st, ip, op, DSP_BLOCK);
    }
}
