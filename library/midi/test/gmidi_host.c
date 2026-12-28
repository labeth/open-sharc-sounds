/* ENGMODEL-OWNER-UNIT: FU-SND-GUITAR-MIDI */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * Runs guitar-to-midi.c on the PC: 48 kHz float samples on stdin, events on stdout as
 * "<sample> <on|off|bend> <note or semitones> <velocity>". An event's time is the end of the block
 * that found it: the block must be complete before it can be processed.
 * Arguments: index=value pairs set parameters; --state prints the state's size in words, --thru
 * the loudest output sample as "<sample> out <level> 0" at the end, --windows the window of every lag as
 * "<Speed in hundredths> <lag> <samples>", also for the numbers next to each Speed. */
#include "../guitar-to-midi.c"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static unsigned long now;

/* TRLC-LINKS: REQ-SND-888 */
static float louder(float peak, const float *x)
{
    uint32_t t;
    for (t = 0u; t < DSP_BLOCK; t++) {
        if (fabsf(x[t]) > peak) peak = fabsf(x[t]);
    }
    return peak;
}

/* TRLC-LINKS: REQ-SND-861 */
static void windows(uint32_t hundredths, float hair)
{
    const float speed = (float)hundredths * 0.01f * hair;
    uint32_t lag;
    for (lag = LAG_MIN; lag < LAGS; lag++)
        (void)printf("%u %u %u\n", hundredths, lag, window_of(speed, lag));
}

/* TRLC-LINKS: REQ-SND-861 */
static int all_windows(void)
{
    uint32_t i;
    for (i = 0u; i <= 100u; i++) {
        windows(i, 1.0f - 1.2e-7f);
        windows(i, 1.0f);
        windows(i, 1.0f + 1.2e-7f);
    }
    return 0;
}

/* TRLC-LINKS: REQ-SND-860 */
int mod_emit_event(uint32_t kind, const uint32_t *a, uint32_t n)
{
    (void)n;
    if (kind == EV_NOTE_ON) (void)printf("%lu on %u %.3f\n", now, a[0], (double)u2f(a[1]));
    if (kind == EV_NOTE_OFF) (void)printf("%lu off %u 0\n", now, a[0]);
    if (kind == EV_BEND) (void)printf("%lu bend %.4f 0\n", now, (double)u2f(a[0]));
    return 1;
}

/* TRLC-LINKS: REQ-SND-860 */
int main(int argc, char **argv)
{
    static g2m st;
    float in[DSP_BLOCK];
    float out[DSP_BLOCK];
    float *ip = in;
    float *op = out;
    float peak = 0.0f;
    int thru = 0;
    int i;
    (void)module_class.init(&st);
    for (i = 1; i < argc; i++) {
        const char *e = strchr(argv[i], '=');
        if (strcmp(argv[i], "--state") == 0) {
            (void)printf("%zu\n", sizeof(g2m) / sizeof(float));
            return 0;
        }
        if (strcmp(argv[i], "--windows") == 0) return all_windows();
        if (strcmp(argv[i], "--thru") == 0) thru = 1;
        if (e != NULL)
            module_class.param(&st, (uint32_t)strtoul(argv[i], NULL, 10), strtof(e + 1, NULL));
    }
    while (fread(in, sizeof(float), DSP_BLOCK, stdin) == DSP_BLOCK) {
        now += DSP_BLOCK;
        module_class.process(&st, &ip, &op, DSP_BLOCK);
        peak = louder(peak, out);
    }
    if (thru != 0) (void)printf("%lu out %.4f 0\n", now, (double)peak);
    return 0;
}
