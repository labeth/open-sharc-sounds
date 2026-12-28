/* SPDX-License-Identifier: GPL-3.0-or-later */
/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* A sound that plays an impulse response, linked beside this file, when the response is not there, goes, comes or has
 * an odd length: its set-up comes to an end within MOST calls of idle(), and what it plays then is what
 * docs/sound-modules.md says. Its parameter 0 is the choice of the response. Prints the most calls that were needed. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../host/services.h"

extern const blk_class module_class; /* the sound */

enum { MOST = 512, LOOKS = 21, SECOND = 1500, READ = 3 * SECOND, LONG = 4 * SECOND, FAR = 200000 };
typedef enum { THERE, MISSING, EMPTY, GOES, COMES, CASES } item_case;

/* The words of the responses 1, 2, ...: from a single one over all that a cabinet and a room play to far more. */
static const uint32_t lengths[] = {1, 100, 1500, 1919, 1920, 1921, 6000, 48000, 143999, 144000, 144001, FAR};
enum { IDS = sizeof lengths / sizeof lengths[0], ROOM = 8 };

static item_case now;
static uint32_t looks, turning, most; /* looks at the item so far; after `turning` of them it goes or comes */

/* Notes a module sends go nowhere here. */
/* TRLC-LINKS: REQ-SND-814 */
int mod_emit_event(uint32_t kind, const uint32_t *a, uint32_t n)
{
    (void)kind, (void)a, (void)n;
    return 1;
}

/* The engine's answer. Without an item, or for one of another kind, it is 0 and the number of words is not touched. */
/* TRLC-LINKS: REQ-SND-814 */
const float *mod_resource(uint32_t id, uint32_t kind, uint32_t *words)
{
    static float item[FAR];
    const int turned = ++looks > turning;
    if (!id || kind != RES_IR || now == MISSING || (now == GOES && turned) || (now == COMES && !turned))
        return 0;
    for (uint32_t i = 0; i < FAR; i += 701u) /* clicks that grow quieter */
        item[i] = 1.0f / (1.0f + 0.001f * (float)i);
    *words = now == EMPTY ? 0u : lengths[id - 1u];
    return item;
}

/* TRLC-LINKS: REQ-SND-814 */
static void expect(int ok, const char *what, uint32_t id)
{
    if (ok)
        return;
    printf("FAIL case %d, response %u, look %u: %s\n", (int)now, id, turning, what);
    exit(1);
}

/* Works until the sound is ready. */
/* TRLC-LINKS: REQ-SND-814 */
static void set_up(void *s, uint32_t id)
{
    uint32_t calls = 0;
    module_class.param(s, 0, (float)id);
    while (module_class.idle(s))
        expect(++calls <= MOST, "the set-up does not come to an end", id);
    most = calls > most ? calls : most;
}

/* A new sound with this response. */
/* TRLC-LINKS: REQ-SND-814 */
static void *fresh(item_case c, uint32_t id, uint32_t turn)
{
    void *s = calloc(1, module_class.state_size);
    acc_forget();
    now = c;
    looks = 0;
    turning = turn;
    expect(s && module_class.init(s), "it does not start", id);
    set_up(s, id);
    return s;
}

/* What it plays for a click every quarter of a second, from block `from` on. */
/* TRLC-LINKS: REQ-SND-814 */
static void play(void *s, uint32_t from, uint32_t blocks, float *y)
{
    for (uint32_t b = from; b < from + blocks; b++) {
        float x[2][DSP_BLOCK] = {{0.0f}}, z[2][DSP_BLOCK] = {{0.0f}};
        float *in[2] = {x[0], x[1]}, *out[2] = {z[0], z[1]};
        x[0][0] = x[1][0] = b % (SECOND / 4u) ? 0.0f : 0.5f;
        module_class.process(s, in, out, DSP_BLOCK);
        (void)module_class.idle(s);
        acc_block();
        memcpy(y + (b - from) * DSP_BLOCK, z[0], sizeof z[0]);
    }
}

/* TRLC-LINKS: REQ-SND-814 */
static void new_sound(item_case c, uint32_t id, float *y)
{
    void *s = fresh(c, id, 0);
    play(s, 0, LONG, y);
    free(s);
}

/* Every response in every case; one that goes or comes does so at many moments of the set-up. */
/* TRLC-LINKS: REQ-SND-814 */
static void ends(void)
{
    for (uint32_t c = THERE; c < CASES; c++)
        for (uint32_t id = 0; id <= IDS; id++)
            for (uint32_t t = 0; t < (c < GOES ? 1u : (uint32_t)LOOKS); t++)
                free(fresh((item_case)c, id, t * t));
}

static float own[LONG * DSP_BLOCK], got[LONG * DSP_BLOCK], full[LONG * DSP_BLOCK];

/* The sound's own voice stands in for an item that is missing, empty, of another kind or gone before it is read. */
/* TRLC-LINKS: REQ-SND-814 */
static void stands_in(void)
{
    static const item_case none[] = {MISSING, EMPTY, GOES};
    new_sound(THERE, 0, own);
    new_sound(THERE, ROOM, full);
    expect(memcmp(full, own, sizeof own) != 0, "a response changes nothing: not tested", ROOM);
    for (uint32_t i = 0; i < sizeof none / sizeof none[0]; i++) {
        new_sound(none[i], ROOM, got);
        expect(!memcmp(got, own, sizeof own), "it does not play its own voice", ROOM);
    }
}

/* An item of any length sounds and stays within bounds. */
/* TRLC-LINKS: REQ-SND-814 */
static void any_length(void)
{
    for (uint32_t id = 1; id <= IDS; id++) {
        float peak = 0.0f;
        new_sound(THERE, id, got);
        for (uint32_t i = 0; i < LONG * DSP_BLOCK; i++) {
            expect(isfinite(got[i]), "it plays what is no number", id);
            peak = fmaxf(peak, fabsf(got[i]));
        }
        expect(peak > 0.001f && peak < 10.0f, "it is silent or far too loud", id);
    }
}

/* A response that has been read plays on when its item goes; the room reads its last words 2.4 s after the start. */
/* TRLC-LINKS: REQ-SND-814 */
static void plays_on(void)
{
    void *s = fresh(THERE, ROOM, 0);
    play(s, 0, READ, got);
    now = MISSING;
    play(s, READ, LONG - READ, got + READ * DSP_BLOCK);
    expect(!memcmp(got, full, sizeof full), "it changes when the item goes", ROOM);
    free(s);
}

/* One that goes while the room still reads it leaves the sound's own voice behind, or the cabinet that has read it. */
/* TRLC-LINKS: REQ-SND-814 */
static void falls_back(void)
{
    const uint32_t last = (LONG - SECOND / 4u) * DSP_BLOCK, size = (SECOND / 4u) * DSP_BLOCK;
    void *s = fresh(THERE, ROOM, 0);
    now = MISSING;
    play(s, 0, LONG, got);
    float off = 0.0f, loud = 0.0f, same = 0.0f;
    for (uint32_t i = last; i < last + size; i++) {
        off += (got[i] - own[i]) * (got[i] - own[i]);
        same += (got[i] - full[i]) * (got[i] - full[i]);
        loud += own[i] * own[i];
    }
    expect(fminf(off, same) < 0.001f * loud, "it plays neither its own voice nor the response", ROOM);
    free(s);
}

/* An item that comes when the sound's own voice has been set up is taken by the next sound that chooses it. */
/* TRLC-LINKS: REQ-SND-814 */
static void waits(void)
{
    void *s = fresh(MISSING, ROOM, 0);
    play(s, 0, READ, got);
    now = THERE;
    play(s, READ, LONG - READ, got + READ * DSP_BLOCK);
    expect(!memcmp(got, own, sizeof own), "it changes by itself", ROOM);
    free(s);
    new_sound(THERE, ROOM, got);
    expect(!memcmp(got, full, sizeof full), "a new sound does not take it", ROOM);
}

/* TRLC-LINKS: REQ-SND-814 */
int main(void)
{
    ends();
    stands_in();
    any_length();
    plays_on();
    falls_back();
    waits();
    printf("%u\n", most);
    return 0;
}
