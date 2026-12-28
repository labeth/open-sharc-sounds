/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
 * SPDX-License-Identifier: GPL-3.0-or-later
 * What the functions of the import table (block.h) that contract.txt cannot describe read, write
 * and ask of their caller, for the check of a module's memory accesses (src/bounds.rs). This is
 * only analysed, never run: a loop stands for "any of these words".
 */

/* (so that a message can name the function of the import table) */
#define ALWAYS_INLINE __attribute__((always_inline)) inline

/* Any value; contract.txt knows it. */
extern uint32_t any_word(void);

/* The transport is as large as contract.txt says. */
typedef char transport_words[sizeof(transport) == 21u * sizeof(uint32_t) ? 1 : -1];

/* An access that is only proven where `ok` is certain: what a function asks of its caller. */
/* TRLC-LINKS: REQ-SND-074 */
ALWAYS_INLINE static void ask(uint32_t ok)
{
    static const float none[1];
    (void)*(const volatile float *)&none[ok ? 0u : 1u];
}

/* TRLC-LINKS: REQ-SND-074 */
ALWAYS_INLINE static void reads(const float *p, uint32_t n)
{
    uint32_t i;
    for (i = 0; i < n; i++)
        (void)*(const volatile float *)&p[i];
}

/* What the engine keeps for itself in the module's memory (it follows the addresses in it): the
 * models only write 0 there, so any other value is the module's own store. */
/* TRLC-LINKS: REQ-SND-074 */
ALWAYS_INLINE static void untouched(const uint32_t *p, uint32_t n)
{
    uint32_t i;
    for (i = 0; i < n; i++)
        ask(p[i] == 0u);
}

/* TRLC-LINKS: REQ-SND-074 */
int mod_emit_event(uint32_t kind, const uint32_t *a, uint32_t n)
{
    (void)kind;
    ask(n <= 4u);
    reads((const float *)a, n);
    return 1;
}

/* TRLC-LINKS: REQ-SND-074 */
void mod_meters(const float *v, uint32_t n)
{
    ask(n <= 4u);
    reads(v, n);
}

/* The kernel counts its loops down from taps - 1 and n: too small a number runs without an end. */
/* TRLC-LINKS: REQ-SND-074 */
void fir_f_run(fir_f *f, const float *x, float *y)
{
    uint32_t i, taps = f->taps, n = f->n;
    float *hist = f->hist;
    ask(taps >= 2u && n == DSP_BLOCK);
    reads(f->h, taps + 2u);
    reads(x, n);
    for (i = 0; i < FIR_PAD + taps - 1u + n; i++)
        hist[i] = 1.0f;
    for (i = 0; i < n; i++)
        y[i] = 1.0f;
}

/* TRLC-LINKS: REQ-SND-074 */
void acc_ch_set(acc_ch *c, const float *coef, uint32_t taps, const float *in, uint32_t in_len,
                uint32_t ii, float *out)
{
    uint32_t i;
    ask(taps >= 1u && ii < in_len);
    reads(coef, taps);
    reads(in, in_len);
    for (i = 0; i < DSP_BLOCK; i++)
        out[i] = 1.0f;
    for (i = 0; i < 13u; i++)
        c->tcb[i] = 0u;
}

/* TRLC-LINKS: REQ-SND-074 */
uint32_t acc_add(acc_ch *c)
{
    untouched(c->tcb, 13u);
    return any_word();
}

/* The words of the neural amp's state. */
#define NAM_WORDS 44u

/* TRLC-LINKS: REQ-SND-074 */
void *mod_nam_new(void)
{
    return mem_alloc(NAM_WORDS * sizeof(uint32_t), MEM_INT);
}

/* TRLC-LINKS: REQ-SND-074 */
uint32_t mod_nam_load(void *h, uint32_t id)
{
    (void)id;
    untouched(h, NAM_WORDS);
    return any_word();
}

/* TRLC-LINKS: REQ-SND-074 */
void mod_nam_run(void *h, const float *x, float *y)
{
    uint32_t i;
    untouched(h, NAM_WORDS);
    reads(x, DSP_BLOCK);
    for (i = 0; i < DSP_BLOCK; i++)
        y[i] = 1.0f;
}
