/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC */
/* The engine's services for a module under measurement (block.h): the same functions as the
 * engine's, with memory that is never moved to fast blocks, so that measured cycles are the
 * slowest placement. The host sets the arenas and reads the counters by symbol. */
#include "block.h"

uint32_t rt_ext, rt_ext_end; /* the external arena: next free word, end */
uint32_t rt_inner;           /* words of internal memory that the module asked for: it gets none (sim.rs) */
uint32_t rt_ext_start, rt_failed;
uint32_t rt_refuse; /* the request for external memory to refuse, counted from 1; 0: none */
uint32_t rt_events, rt_event[6]; /* events sent: count, the last one */
uint32_t rt_reports;
float rt_meter[4];
/* What the engine's services take there beyond what they take here, in cycles; firmware
 * dsp/harness/dsp-tests tests/modules.rs fails when a figure is too small. Of the kernels: an instruction
 * for each tap and sample, the loops around them and the shift of the history (dsp/asm/fir.s, engine/acc.c). */
#define RESOURCE_CYCLES  150u
#define EVENT_CYCLES     80u
#define METERS_CYCLES    80u
#define REPORT_CYCLES(n) (50u + 10u * (n))
#define FIR_CYCLES(taps) (DSP_BLOCK * ((taps) + 13u) + 3u * (taps) + 80u)
#define ACC_CYCLES       100u
/* What the core waits while the accelerator runs a channel: two cycles at most for each word that the channel
 * moves (reckoned: abi/limits.toml, ir_wait). The words are its taps, the window of its input, its outputs and
 * its control block; with more than 1024 taps each further pass reads a block of the input again, and reads and
 * writes the sums. */
#define ACC_PASSES(taps) (((taps) + 1023u) / 1024u)
#define ACC_WORDS(taps)  (2u * (taps) + 2u * DSP_BLOCK + 14u + (ACC_PASSES(taps) - 1u) * (3u * DSP_BLOCK - 1u))
#define ACC_WAIT(taps)   (2u * ACC_WORDS(taps))
uint32_t rt_services;
uint32_t rt_block = DSP_BLOCK;
uint32_t rt_response, rt_response_words; /* the impulse response of every id but 0; 0 words: none */
transport g_tp;

/* TRLC-LINKS: REQ-SND-633 */
void mem_zero(void *p, uint32_t n)
{
    uint32_t i, *w = (uint32_t *)p;
    for (i = 0; i < n; i++)
        w[i] = 0;
}

/* TRLC-LINKS: REQ-SND-633 */
uint32_t mem_region_words(uint32_t region)
{
    return region == MEM_INT ? 0u : rt_ext_end - rt_ext;
}

/* Whether this request for external memory is the one to refuse. */
/* TRLC-LINKS: REQ-SND-130 */
static int refused(void)
{
    return rt_refuse != 0u && --rt_refuse == 0u;
}

/* TRLC-LINKS: REQ-SND-633 */
void *mem_alloc_raw(uint32_t sz, uint32_t region)
{
    uint32_t words = (sz / sizeof(uint32_t) + 1u) & ~1u, at = rt_ext;
    if (region == MEM_INT) {
        rt_inner += words;
        return 0;
    }
    if (words > mem_region_words(region) || refused()) {
        rt_failed = 1u;
        return 0;
    }
    rt_ext = at + words;
    return (void *)at;
}

/* TRLC-LINKS: REQ-SND-633 */
void *mem_alloc(uint32_t sz, uint32_t region)
{
    void *p = mem_alloc_raw(sz, region);
    if (p)
        mem_zero(p, sz / sizeof(uint32_t));
    return p;
}

/* TRLC-LINKS: REQ-SND-633 */
void *mem_alloc_hot(uint32_t sz, float **slot)
{
    *slot = (float *)mem_alloc(sz, MEM_EXT);
    return *slot;
}

/* TRLC-LINKS: REQ-SND-633, REQ-SND-090 */
const uint32_t *res_get(uint32_t id, uint32_t *words)
{
    (void)id;
    rt_services += RESOURCE_CYCLES;
    *words = 0;
    return 0;
}

/* TRLC-LINKS: REQ-SND-633, REQ-SND-090 */
const float *mod_resource(uint32_t id, uint32_t kind, uint32_t *words)
{
    rt_services += RESOURCE_CYCLES;
    *words = id != 0u && kind == RES_IR ? rt_response_words : 0u;
    return *words != 0u ? (const float *)rt_response : 0;
}

/* TRLC-LINKS: REQ-SND-633, REQ-SND-090 */
int engine_report(uint32_t id, const uint32_t *payload, uint32_t n)
{
    (void)id;
    (void)payload;
    rt_services += REPORT_CYCLES(n);
    rt_reports++;
    return 1;
}

/* TRLC-LINKS: REQ-SND-633 */
float hf(uint32_t u)
{
    return (u >> 23 & 0xFFu) == 0xFFu ? 0.0f : u2f(u);
}

/* TRLC-LINKS: REQ-SND-633 */
float hf01(uint32_t u)
{
    float x = hf(u);
    return x < 0.0f ? 0.0f : x > 1.0f ? 1.0f : x;
}

static uint32_t rt_block_events;

/* TRLC-LINKS: REQ-SND-626, REQ-SND-090 */
int mod_emit_event(uint32_t kind, const uint32_t *a, uint32_t n)
{
    uint32_t i;
    if (rt_block_events >= 16u || n > 4u)
        return 0;
    rt_services += EVENT_CYCLES;
    rt_block_events++;
    rt_events++;
    rt_event[0] = kind;
    rt_event[1] = n;
    for (i = 0; i < n; i++)
        rt_event[2u + i] = a[i];
    return 1;
}

/* TRLC-LINKS: REQ-SND-618, REQ-SND-090 */
void mod_meters(const float *v, uint32_t n)
{
    uint32_t i;
    rt_services += METERS_CYCLES;
    for (i = 0; i < n && i < 4u; i++)
        rt_meter[i] = v[i];
}

/* TRLC-LINKS: REQ-SND-633 */
float transport_phase(float period_steps)
{
    float x = ((float)(g_tp.step % 48u) + g_tp.frac) / period_steps;
    return x - (float)(int)x;
}

/* TRLC-LINKS: REQ-SND-633 */
uint32_t acc_available(void)
{
    return 1;
}

/* TRLC-LINKS: REQ-SND-633 */
uint32_t acc_ready(void)
{
    return 1;
}

/* TRLC-LINKS: REQ-SND-633 */
void acc_ch_set(acc_ch *c, const float *coef, uint32_t taps, const float *in, uint32_t in_len,
                uint32_t ii, float *out)
{
    (void)coef, (void)in, (void)in_len, (void)ii, (void)out;
    c->tcb[0] = taps;
}

/* TRLC-LINKS: REQ-SND-633, REQ-SND-090 */
uint32_t acc_add(acc_ch *c)
{
    rt_services += ACC_CYCLES + ACC_WAIT(c->tcb[0]);
    return 1;
}

/* (its sound is that of no response; the host adds the cycles of the engine's kernel) */
/* TRLC-LINKS: REQ-SND-071, REQ-SND-633, REQ-SND-090 */
void fir_f_run(fir_f *f, const float *x, float *y)
{
    uint32_t i;
    rt_services += FIR_CYCLES(f->taps);
    for (i = 0; i < rt_block; i++)
        y[i] = x[i];
}

/* TRLC-LINKS: REQ-SND-633 */
void *mod_nam_new(void)
{
    return &rt_reports;
}

/* TRLC-LINKS: REQ-SND-633 */
uint32_t mod_nam_load(void *h, uint32_t id)
{
    (void)h, (void)id;
    return 0;
}

/* TRLC-LINKS: REQ-SND-633 */
void mod_nam_run(void *h, const float *x, float *y)
{
    uint32_t i;
    (void)h;
    for (i = 0; i < rt_block; i++)
        y[i] = x[i];
}

/* Before each block: the transport runs at rt_tick's tempo. */
/* TRLC-LINKS: REQ-SND-633 */
void rt_tick(uint32_t mbpm)
{
    uint32_t o = 0, left = rt_block;
    rt_block_events = 0;
    g_tp.started = !g_tp.playing;
    if (g_tp.started) {
        g_tp.playing = 1u;
        g_tp.rem = TP_UNITS_PER_STEP - 1u;
        g_tp.step = 0xFFFFFFFFu;
    }
    g_tp.mbpm = mbpm;
    g_tp.bpm = (float)mbpm * 0.001f;
    g_tp.inc = (float)mbpm / (float)TP_UNITS_PER_STEP;
    g_tp.trig_n = 0;
    for (; o < left; o++) {
        if (g_tp.rem + mbpm >= TP_UNITS_PER_STEP) {
            g_tp.rem = g_tp.rem + mbpm - TP_UNITS_PER_STEP;
            g_tp.step++;
            if (g_tp.trig_n < TP_MAX_TRIG) {
                g_tp.trig_off[g_tp.trig_n] = o;
                g_tp.trig_step[g_tp.trig_n++] = g_tp.step;
            }
        } else {
            g_tp.rem += mbpm;
        }
    }
    g_tp.frac = (float)g_tp.rem / (float)TP_UNITS_PER_STEP;
}
