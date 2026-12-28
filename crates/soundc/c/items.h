/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
 * SPDX-License-Identifier: GPL-3.0-or-later
 * The library items the engine gives a module, for the check of its memory accesses
 * (src/bounds.rs): null, or any number of words. This is part of the module's own C there, so that
 * the check sees that the number and the words are those of one call. It is only analysed, never run.
 */
#define HX_ITEM static __attribute__((always_inline)) inline

/* Any value; contract.txt knows it. */
extern uint32_t any_word(void);

/* No item has more words (2^21 - 1: 8 MB). */
#define HX_ITEM_WORDS 2097151u

/* The number is also written where there is no item (then the engine writes 0). */
/* TRLC-LINKS: REQ-SND-074 */
HX_ITEM const float *hx_mod_resource(uint32_t id, uint32_t kind, uint32_t *words)
{
    uint32_t n = any_word() & HX_ITEM_WORDS;
    (void)id, (void)kind;
    if (words)
        *words = n;
    return (const float *)mem_alloc_raw(n * sizeof(float), MEM_EXT);
}

/* TRLC-LINKS: REQ-SND-074 */
HX_ITEM const uint32_t *hx_res_get(uint32_t id, uint32_t *words)
{
    return (const uint32_t *)hx_mod_resource(id, RES_IR, words);
}

#define mod_resource hx_mod_resource
#define res_get hx_res_get
