/* ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC */
/* The state of a module: its Faust program (`md`, once per voice), the program of the effect
 * after the voices (`fx`), and the wrapper's own. */
#define HX_ALL     ((1u << HX_NV) - 1u)
#define HX_NOWHERE 0xFFFFFFFFu /* the place of a control that the program does not have */

#define HX_CLEAR_WORDS 4096u /* external words cleared in one idle call, at most */
#define HX_PIECE       1024u /* and in one go */

typedef struct {
    float unused;             /* where controls a voice lacks are written */
    uint32_t dirty, fx_dirty; /* programs with changed controls (a bit per voice) */
    uint32_t clearing, clear_at;
    md v[HX_NV];
#if HX_FX
    fx e;
#endif
#if HX_VOICES
    hx_alloc a;
#endif
#if HX_KEYS
    uint32_t keys_on;
    float keys[HX_KEYS];   /* struck, not played yet */
    float struck[HX_KEYS]; /* the controls' values */
#endif
} hx_state;

/* A MIDI controller that moves a control from min to min + range. */
typedef struct {
    uint32_t number, control;
    float min, range;
} hx_ctrl;

/* A MIDI note that strikes the k-th key. */
typedef struct {
    uint32_t note, key;
} hx_key;
