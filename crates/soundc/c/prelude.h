/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC */
/* What Faust's C expects around it (its UI and metadata functions are cut out). */
#include <math.h>
#define FAUSTFLOAT float
#define RESTRICT __restrict__
#define HX_COLD __attribute__((cold))
#define max(a, b) hx_max(a, b)
#define min(a, b) hx_min(a, b)

/* TRLC-LINKS: REQ-SND-610 */
static inline int hx_max(int a, int b)
{
    return a > b ? a : b;
}

/* TRLC-LINKS: REQ-SND-610 */
static inline int hx_min(int a, int b)
{
    return a < b ? a : b;
}

/* The value of larger magnitude. */
/* TRLC-LINKS: REQ-SND-618 */
static inline float hx_louder(float a, float b)
{
    return fabsf(b) > fabsf(a) ? b : a;
}

/* TRLC-LINKS: REQ-SND-625 */
HX_COLD static void hx_silence(float *const *out, uint32_t channels)
{
    uint32_t i;
    for (i = 0; i < channels; i++)
        mem_zero(out[i], DSP_BLOCK);
}
