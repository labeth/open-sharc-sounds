/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* One C sound module (docs/sound-modules.md section 4) run on a computer as the engine runs it on the unit: in
 * the tests of the library and, as WebAssembly, in the page of the studio. Build with -ffp-contract=off and
 * without -ffast-math: the unit rounds each operation, and services.h marks with NaN what is not there yet. */
#ifndef NODE_H
#define NODE_H

#include <math.h>
#include <stdint.h>
#include <stdlib.h>

#include "services.h"

#define MOST_CALLS 100000u /* of idle() in a row; a module that needs more never ends */

extern const blk_class module_class; /* the module, linked beside its host */

typedef struct {
    float v[BLK_MAX_PARAMS], sent[BLK_MAX_PARAMS]; /* the controls, and what the module knows of them */
    void *state;
    uint32_t blocks;
    /* idle() runs after one block in so many: 1 is a DSP with time to spare, more a full one, and with 0 it
     * runs until it is done, also while the accelerator still works on the block. */
    uint32_t idle_every;
} node;

/* A new node with the values in v; 0 when the module gets no memory. */
/* TRLC-LINKS: REQ-SND-813 */
static int node_init(node *d)
{
    acc_forget();
    free(d->state);
    d->state = calloc(1, module_class.state_size);
    d->blocks = 0;
    for (uint32_t i = 0; i < module_class.n_params; i++) d->sent[i] = NAN;
    return d->state && module_class.init(d->state);
}
/* idle() until it has nothing left to do; 0 when that never comes. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-833 */
static int node_finish_work(node *d)
{
    uint32_t calls = 0;
    if (!module_class.idle) return 1;
    while (module_class.idle(d->state))
        if (++calls > MOST_CALLS) return 0;
    return 1;
}
/* As the engine does it: until the sound is ready, then once beside a block. */
/* TRLC-LINKS: REQ-SND-813, REQ-SND-833 */
static int node_work_beside(node *d)
{
    uint32_t block = d->blocks++;
    if (block == 0u || d->idle_every == 0u) return node_finish_work(d);
    if (module_class.idle && block % d->idle_every == 0u) (void)module_class.idle(d->state);
    return 1;
}
/* Tells the module the controls that have changed. */
/* TRLC-LINKS: REQ-SND-813 */
static void node_controls(node *d)
{
    for (uint32_t i = 0; i < module_class.n_params; i++)
        if (d->v[i] != d->sent[i]) module_class.param(d->state, i, d->sent[i] = d->v[i]);
}
/* One block of DSP_BLOCK samples after node_controls; 0 when idle() never ends. */
/* TRLC-LINKS: REQ-SND-813 */
static int node_play(node *d, float *const *in, float *const *out)
{
    int ends = node_work_beside(d);
    module_class.process(d->state, in, out, DSP_BLOCK);
    if (d->idle_every == 0u) ends = node_finish_work(d) && ends;
    acc_block();
    return ends;
}

#endif
