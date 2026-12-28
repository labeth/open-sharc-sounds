/* Pinned-firmware harness for crates/sound-ref/tests/fw_drums.rs. One hit per voice of the engine's drums block (host build), mono tA before the pan stage. */
#include "drums.c"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
transport g_tp;
void *mem_alloc(uint32_t size, uint32_t region) { (void)region; return calloc(1, size); }
int engine_report(uint32_t id, const uint32_t *p, uint32_t n) { (void)id; (void)p; (void)n; return 0; }
/* host floats as engine/proto.c defines them (non-finite 0; hf01 also clamped to [0, 1]) */
float hf(uint32_t u)
{
    float f = u2f(u);
    return dm_finite(f) ? f : 0.0f;
}
float hf01(uint32_t u)
{
    float f = hf(u);
    return f < 0.0f ? 0.0f : (f > 1.0f ? 1.0f : f);
}
int main(int argc, char **argv)
{
    /* args: tune[8] decay[8] ; writes per voice/mode: u32 count, float samples */
    static drums_st d;
    static float L[DSP_BLOCK], R[DSP_BLOCK];
    uint32_t v, k;
    for (v = 0; v < 8; v++) {
        uint32_t modes = v == V_PERC ? 2 : 1, m;
        for (m = 0; m < modes; m++) {
            memset(&d, 0, sizeof d);
            drums_init(&d);
            for (k = 0; k < 8; k++) {
                d.tune[k] = argc > 16 ? (float)atof(argv[1 + k]) : 0.0f;
                d.decay[k] = argc > 16 ? (float)atof(argv[9 + k]) : 1.0f;
            }
            trigger(&d, v, 1.0f, 0.0f, m);
            float buf[48000 * 4];
            uint32_t n = 0;
            while (d.v[v].active && n + DSP_BLOCK <= 48000 * 4) {
                render(&d, v, L, R, 0, DSP_BLOCK);
                memcpy(buf + n, tA, sizeof tA);
                n += DSP_BLOCK;
            }
            fwrite(&n, 4, 1, stdout);
            fwrite(buf, 4, n, stdout);
        }
    }
    return 0;
}
