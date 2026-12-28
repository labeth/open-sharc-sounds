/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* gather() of the chord shifter reads the spectrum of a voice and nothing behind it: the two words after each
 * half of it are zero in one run and not a number in the other, and what comes out has to be the same. A
 * sanitizer does not see such a read, for the words belong to the same struct. */
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#include "../pitch/chord_shifter.c"

#include "../host/services.h"

enum { BEHIND = 2 };
static shifter box;

/* The halves of the spectrum of voice v by their place in the struct, so that a word behind one can be named. */
/* TRLC-LINKS: REQ-SND-836 */
static float *half(uint32_t v, int imaginary)
{
    const size_t at = imaginary ? offsetof(shifter, im) : offsetof(shifter, re);
    return (float *)(void *)((char *)&box + at) + v * HALF;
}

/* What gather() makes of a spectrum of ones when `mark` lies behind both halves of it. */
/* TRLC-LINKS: REQ-SND-836 */
static void gathered(uint32_t v, float mark, float *x)
{
    memset(&box, 0, sizeof box);
    for (uint32_t k = MARGIN; k < HALF; k++)
        half(v, 0)[k] = half(v, 1)[k] = 1.0f;
    for (uint32_t k = HALF; k < HALF + BEHIND; k++)
        half(v, 0)[k] = half(v, 1)[k] = mark;
    gather(&box, v);
    memcpy(x, box.x, sizeof box.x);
}

/* TRLC-LINKS: REQ-SND-836 */
int main(void)
{
    static float plain[SIZE], marked[SIZE];
    uint32_t faults = 0;
    for (uint32_t v = 0; v < VOICES; v++) {
        uint32_t other = 0, silent = 0;
        gathered(v, 0.0f, plain);
        gathered(v, NAN, marked);
        for (uint32_t i = 0; i < SIZE; i++) {
            other += plain[i] != marked[i];
            silent += plain[i] == 0.0f;
        }
        printf("voice %u: %u words depend on what lies behind it, %u of %u are silent\n", v, other, silent, SIZE);
        faults += other > 0u || silent == SIZE;
    }
    return faults > 0u;
}
