/* ENGMODEL-OWNER-UNIT: FU-SND-DSP
 * Cab IR on the FIR accelerator (ADSP-214xx HWR ch. 7) through the libsharc-rt driver
 * sharc_fir_accel_f (open-sharc-toolchain), same block interface as the other blocks.
 * The call starts the accelerator and polls until the block is done, so the measured core
 * cycles are the accelerator latency; an interrupt-driven variant frees the core meanwhile. */
#include <accel.h>

typedef struct {
    const float *h; /* IR, natural order */
    int taps;
    float *state;   /* taps - 1 */
    float *work;    /* SHARC_FIR_ACCEL_F_WORK(n, taps) */
} cab_accel_state;

/* TRLC-LINKS: REQ-SND-200, REQ-SND-010 */
void cab_accel_process(cab_accel_state *s, const float *in, float *out, int n)
{
    sharc_fir_accel_f(in, out, n, s->h, s->taps, s->state, s->work);
}
