/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY
 * SPDX-License-Identifier: GPL-3.0-or-later
 * A pitch shifter for chords: every partial of the sound is found and moved by itself.
 *
 * declare name "Chord Shifter";
 * declare author "open-helixlt contributors";
 * declare license "GPL-3.0-or-later";
 * declare version "1.0.0";
 * declare description "Two clean voices for whole chords, up to an octave up or down. It needs a DSP to itself; the voices come up to 48 ms late";
 * declare helix_class "pitch";
 * declare helix_size "large";
 * declare helix_module "org.openhelix.pitch.chord_shifter";
 * declare helix_test "cycles=75,code=4000";  (a large module: a DSP to itself)
 * declare tags "pitch,poly,chords,tuning,octave";
 *
 * A phase vocoder (J. Laroche, M. Dolson, "New phase-vocoder techniques for pitch-shifting,
 * harmonizing and other exotic effects", WASPAA 1999): every HOP blocks a spectrum of the last
 * moments is taken. The bins around each peak belong to one partial; they move together by whole
 * bins and turn together, so that the partial runs at its new frequency without a break.
 *
 * Two changes make it fit for playing. The spectrum is taken in four ranges at 3, 6, 12 and 24 kHz,
 * long at low and short at high frequencies, so that treble and attacks come early. And the
 * windows are lopsided: they rise steeply at the newest samples and die away slowly into the past,
 * which separates close notes nearly as well as a long even window at a fraction of its delay.
 */
#include <math.h>

#include "block.h"
#include "gain.h"
#include "fourier.h"
#include "halfband.h"

#define TAU     6.2831853f
#define RANGES  4u                  /* 24, 12, 6 and 3 kHz */
#define VOICES  2u
#define HOP     4u                  /* blocks from one spectrum to the next: one for each range */
#define SIZE    1024u               /* samples in a spectrum, at the rate of its range */
#define HALF    (SIZE / 2u)
#define SPAN    (DSP_BLOCK * HOP / 2u) /* samples of a hop at 24 kHz */
#define MARGIN  16u                 /* room below bin 0 of a voice */
#define PEAKS   (HALF / 2u)
#define BIN_TURN (1u << 22)         /* a turn / SIZE, in parts of 2^32 */
#define BINS    SIZE                /* bins that all ranges look at, with room to spare */
#define ROOM    0.42f               /* highest output frequency / sampling rate of a range */
/* The power of a partial that has died, about -88 dBFS: it gives its phase back. In its last remains rounding finds the
 * peaks, other ones in the unit than on a PC, and the next note would begin with their phases. */
#define SPENT   1.0e-4f
#define SHELF   0.25f               /* one pole at 2.2 kHz: where Bright begins */

enum { P_SHIFT1, P_SHIFT2, P_LEVEL1, P_LEVEL2, P_DIRECT, P_LEVEL, P_FINE1, P_FINE2, P_SPREAD, P_BRIGHT,
       PARAMS };

typedef struct { float re, im; } cplx;

/* Bins from..end-1 around a peak, which move together: its frequency in bins, and by how much more than the middle of
 * its bin it turns in a hop. */
typedef struct { uint32_t from, end, peak; float bin; int32_t beside; } partial;

/* One frequency range; frequencies in bins, phases in parts of 2^32 of a turn, signals oldest first. Complex
 * values are pairs of floats. A voice adds up its phases for as long as something sounds: whole numbers do it without
 * rounding, which would lead them astray, and lose whole turns by themselves. */
typedef struct {
    uint32_t block, hop;            /* samples in a block and in a hop, at its rate */
    uint32_t centre;                /* age of the sample in the middle of a frame, odd */
    float bottom, top;              /* peaks bottom..top belong to this range */
    uint32_t low, high;             /* bins low..high-1 are looked at */
    float in[SIZE + SPAN];
    float window[SIZE], fade[2u * SPAN];
    float *was;                     /* the last spectrum, bins 0..high-1 */
    uint32_t *turn[VOICES];         /* what every bin has been turned by */
    float out[VOICES][2u * SPAN];   /* a finished hop, and one that waits for its second half */
} range;

typedef struct {
    float v[PARAMS];
    float gain[VOICES], dry, side, treble[VOICES];
    uint32_t tick;
    range r[RANGES];
    float was[2u * BINS];           /* where the ranges have theirs, one after the other */
    uint32_t turn[VOICES][BINS];
    float down[RANGES][2u * HALFBAND_TAPS + DSP_BLOCK];         /* input of each halving */
    float up[VOICES][RANGES][HALFBAND_TAPS + DSP_BLOCK / 2u];   /* input of each doubling */
    float root[SIZE];               /* the SIZE-th roots of one: cosine, sine */
    fourier_plan plan;
    float turns[3u * SIZE / 2u];
    float x[SIZE], y[SIZE];           /* what is being transformed, and room for it */
    float bin[SIZE], power[HALF];   /* the spectrum being moved */
    float re[VOICES][HALF], im[VOICES][HALF]; /* where the voices have it, MARGIN bins later */
    partial p[PEAKS];
    uint32_t peaks;
} shifter;

static const blk_param params[PARAMS] = {
    [P_SHIFT1] = {-12.0f, 12.0f, -2.0f, 0u},
    [P_SHIFT2] = {-12.0f, 12.0f, 12.0f, 0u},
    [P_LEVEL1] = {0.0f, 100.0f, 100.0f, PF_SMOOTH},
    [P_LEVEL2] = {0.0f, 100.0f, 0.0f, PF_SMOOTH},
    [P_DIRECT] = {0.0f, 100.0f, 0.0f, PF_SMOOTH},
    [P_LEVEL] = {-24.0f, 6.0f, 0.0f, PF_SMOOTH},
    [P_FINE1] = {-50.0f, 50.0f, 0.0f, PF_SMOOTH},
    [P_FINE2] = {-50.0f, 50.0f, 0.0f, PF_SMOOTH},
    [P_SPREAD] = {0.0f, 100.0f, 0.0f, PF_SMOOTH},
    [P_BRIGHT] = {-6.0f, 9.0f, 0.0f, PF_SMOOTH},
};

/* Peaks from `from` (Hz) to `to` belong to a range; the window rises over the newest `rise` samples, and
 * the frame's middle is `centre` samples old. */
static const struct { float from, to; uint32_t rise, centre; } plan[RANGES] = {
    {2200.0f, 10000.0f, 300u, 261u}, {900.0f, 2200.0f, 280u, 231u}, {400.0f, 900.0f, 256u, 181u},
    {28.0f, 400.0f, 192u, 111u},
};

/* A low-pass over the bins of a spectrum before all but every fourth are dropped: it keeps the 2 hops around
 * the middle of the frame, and holds down by 60 dB what would fold onto them (least squares). */
#define THIN        4u
#define THIN_MIDDLE 6u
#define FRAME       (SIZE / THIN)
#define THIN_TAPS   HALFBAND_TAPS       /* what dot() takes */
static const float thin[THIN_TAPS] = {
    0.0f,      0.009010f, 0.033447f, 0.072405f, 0.124933f, 0.168609f,
    0.183194f, 0.168609f, 0.124933f, 0.072405f, 0.033447f, 0.009010f,
};

/* The transform of the n complex values in s->x. Returns where it is. */
/* TRLC-LINKS: REQ-SND-836 */
static const float *transform(shifter *s, uint32_t n)
{
    fourier_job job = fourier_begin(&s->plan, s->x, s->y, n);
    while (!fourier_pass(&job, &s->plan)) {
    }
    return job.x;
}

/* The phase of a complex value. */
/* TRLC-LINKS: REQ-SND-836 */
static uint32_t phase_of(const float *z)
{
    return 2u * (uint32_t)(int32_t)(atan2f(z[1], z[0]) * (2147483648.0f / TAU));
}

/* TRLC-LINKS: REQ-SND-836 */
static void multiply(const float *restrict a, const float *restrict b, uint32_t n, float *restrict y)
{
    for (uint32_t i = 0; i < n; i++)
        y[i] = a[i] * b[i];
}

/* Bins low..high of the range's last SIZE samples; time 0 is the middle of the frame. Even and odd
 * samples go through one transform of half the size as real and imaginary parts. */
/* TRLC-LINKS: REQ-SND-836 */
static void analyse(shifter *s, const range *r)
{
    const uint32_t old = SIZE - 1u - r->centre; /* samples before the middle */
    const float *x = r->in + r->hop, *z;
    multiply(x + old, r->window + old, SIZE - old, s->x);
    multiply(x, r->window, old, s->x + SIZE - old);
    z = transform(s, HALF);
    for (uint32_t k = r->low; k < r->high; k++) {
        const float *a = z + 2u * k, *b = z + SIZE - 2u * k, *w = s->root + 2u * k;
        float or = 0.5f * (a[1] + b[1]), oi = 0.5f * (b[0] - a[0]), c = w[0], d = w[1];
        float re = 0.5f * (a[0] + b[0]) + or * c + oi * d, im = 0.5f * (a[1] - b[1]) + oi * c - or * d;
        s->bin[2u * k] = re;
        s->bin[2u * k + 1u] = im;
        s->power[k] = re * re + im * im;
    }
}

/* Divides the bins at the valleys between peaks. */
/* TRLC-LINKS: REQ-SND-836 */
static void divide(shifter *s, const range *r)
{
    const float *power = s->power;
    float was = power[r->low];
    uint32_t from = r->low, peak = from, rising = 1u, n = 0;
    for (uint32_t k = r->low + 1u; k < r->high; k++) {
        float now = power[k];
        if (now > was) {
            if (!rising && n < PEAKS - 1u) {
                s->p[n++] = (partial){from, k, peak, 0.0f, 0};
                from = k;
            }
            rising = 1u;
            peak = k;
        } else {
            rising = 0u;
        }
        was = now;
    }
    s->p[n++] = (partial){from, r->high, peak, 0.0f, 0};
    s->peaks = n;
}

/* The frequency of every peak, from the turn of its bin since the last spectrum: the difference of two phases and not
 * the phase of a quotient, so that what one of them is beside is taken back by the next. */
/* TRLC-LINKS: REQ-SND-836 */
static void measure(shifter *s, range *r)
{
    const uint32_t hops = SIZE / r->hop; /* in a spectrum, a whole number */
    const float bins = (float)hops * (1.0f / 4294967296.0f);
    for (uint32_t i = 0; i < s->peaks; i++) {
        partial *p = &s->p[i];
        uint32_t k = p->peak;
        p->bin = (float)k;
        if ((float)k < r->bottom - 1.0f || (float)k > r->top + 1.0f)
            continue; /* another range has it */
        p->beside = (int32_t)(phase_of(s->bin + 2u * k) - phase_of(r->was + 2u * k) - k * r->hop * BIN_TURN);
        p->bin += (float)p->beside * bins;
    }
    shift(r->was + 2u * r->low, s->bin + 2u * r->low, 2u * (r->high - r->low));
}

/* Adds n bins x, turned by w, to a voice. */
/* TRLC-LINKS: REQ-SND-836 */
static void place(const float *restrict x, float *restrict re, float *restrict im, uint32_t n, cplx w)
{
    const float c = w.re, d = w.im;
    for (uint32_t k = 0; k < n; k++) {
        float a = *x++, b = *x++;
        re[k] += a * c - b * d;
        im[k] += a * d + b * c;
    }
}

/* exp(j angle): the root of one below it, and the rest by its first terms. */
/* TRLC-LINKS: REQ-SND-836 */
static cplx turned(const float *root, uint32_t angle)
{
    float rest = (float)(int32_t)(angle % BIN_TURN) * (TAU / 4294967296.0f), c = 1.0f - 0.5f * rest * rest;
    uint32_t k = angle / BIN_TURN;
    const float *w = root + 2u * (k & (HALF - 1u));
    cplx z = {w[0] * c - w[1] * rest, w[1] * c + w[0] * rest};
    if (k >= HALF) {
        z.re = -z.re;
        z.im = -z.im;
    }
    return z;
}

/* By how much a partial turns in a hop that goes up by `up` parts of 2^30 of its frequency. The middle of its bin makes
 * `steps` parts of SIZE of a turn: the number of the bin times the samples of the hop. */
/* TRLC-LINKS: REQ-SND-836 */
static uint32_t way_of(int32_t up, int32_t steps, int32_t beside)
{
    return (uint32_t)(((int64_t)up * steps) >> 8) + (uint32_t)(((int64_t)up * beside) >> 30);
}

/* Moves the partials of the range for voice v: each by a whole number of bins, the rest is a turn. */
/* TRLC-LINKS: REQ-SND-836, REQ-SND-849 */
static void move(shifter *s, range *r, uint32_t v, float ratio)
{
    const int32_t up = (int32_t)((ratio - 1.0f) * 1073741824.0f), last = (int32_t)(ROOM * (float)SIZE);
    for (uint32_t i = 0; i < s->peaks; i++) {
        const partial *p = &s->p[i];
        if (p->bin < r->bottom || p->bin >= r->top)
            continue;
        float way = (ratio - 1.0f) * p->bin;
        uint32_t turn = way_of(up, (int32_t)(p->peak * r->hop), p->beside);
        uint32_t phase = s->power[p->peak] > SPENT ? r->turn[v][p->peak] + turn : 0u;
        int32_t bins = (int32_t)floorf(way + 0.5f), from = (int32_t)p->from + bins, end = (int32_t)p->end + bins;
        cplx w = turned(s->root, phase);
        for (uint32_t k = p->from; k < p->end; k++)
            r->turn[v][k] = phase;
        from = from < 1 ? 1 : from;
        end = end > last ? last : end;
        if (from >= end)
            continue;
        place(s->bin + 2 * (from - bins), s->re[v] + MARGIN + from, s->im[v] + MARGIN + from, (uint32_t)(end - from), w);
    }
}

/* The window rises over the newest samples and falls over the older ones, as a cosine does; the output
 * frame undoes it, and the thinning of its spectrum, and overlaps with the next. */
/* TRLC-LINKS: REQ-SND-836 */
static void shape(range *r, uint32_t rise, uint32_t centre)
{
    const uint32_t fall = SIZE - rise, n = 2u * r->hop;
    for (uint32_t i = 0; i < SIZE; i++)
        r->window[i] = 0.5f - 0.5f * cosf(0.5f * TAU * (i < fall ? (float)i / (float)fall : (float)(SIZE - i) / (float)rise));
    r->centre = centre;
    for (uint32_t i = 0; i < n; i++) {
        float thinned = 0.0f, time = (float)i - (float)r->hop;
        for (uint32_t k = 0; k < THIN_TAPS; k++)
            thinned += thin[k] * cosf(TAU * time * ((float)k - (float)THIN_MIDDLE) / (float)SIZE);
        r->fade[i] = (0.5f - 0.5f * cosf(TAU * (float)i / (float)n))
                     / (r->window[SIZE - 1u - centre - r->hop + i] * thinned * (float)SIZE / (float)THIN);
    }
}

static const float semitone[12] = {
    1.00000000f, 1.05946309f, 1.12246205f, 1.18920712f, 1.25992105f, 1.33483985f,
    1.41421356f, 1.49830708f, 1.58740105f, 1.68179283f, 1.78179744f, 1.88774863f,
};

/* 2^x, an octave either way and a little more: the nearest semitone from the table, and the rest by its first terms.
 * Without exp2f, whose last digit is another one in the unit than on a PC: the phases add that up. */
/* TRLC-LINKS: REQ-SND-836 */
static float two_to(float x)
{
    float near = floorf(12.0f * x + 0.5f), y = (x - near * (1.0f / 12.0f)) * 0.69314718f;
    uint32_t note = (uint32_t)((int32_t)near + 24);
    float octave = 0.25f * (float)(1u << (note / 12u & 7u));
    return octave * semitone[note % 12u] * (1.0f + y * (1.0f + y * (0.5f + y * (0.16666667f + y * 0.041666667f))));
}

/* TRLC-LINKS: REQ-SND-836 */
static float ratio(const shifter *s, uint32_t v)
{
    return two_to((s->v[P_SHIFT1 + v] + 0.01f * s->v[P_FINE1 + v]) * (1.0f / 12.0f));
}

/* Every fourth bin of voice v into s->x, with its mirror image, so that voice 0 becomes the real and voice 1
 * the imaginary part of the signal. */
/* TRLC-LINKS: REQ-SND-836 */
static void gather(shifter *s, uint32_t v)
{
    for (uint32_t k = 0; k < (HALF - MARGIN) / THIN - 1u; k++) { /* one more would read past the voice; it is silent there */
        const uint32_t from = MARGIN - THIN_MIDDLE + THIN * k;
        float re = dot(thin, s->re[v] + from), im = dot(thin, s->im[v] + from);
        float *up = s->x + 2u * k, *down = s->x + 2u * ((FRAME - k) & (FRAME - 1u));
        if (v == 0u) {
            up[0] += re;
            up[1] += im;
            down[0] += re;
            down[1] -= im;
        } else {
            up[0] -= im;
            up[1] += re;
            down[0] += im;
            down[1] += re;
        }
    }
}

/* The next hop of a range: its first half is added to what the last one left. */
/* TRLC-LINKS: REQ-SND-836 */
static void frame(shifter *s, range *r)
{
    const float *y;
    analyse(s, r);
    divide(s, r);
    measure(s, r);
    clear(s->x, 2u * FRAME);
    for (uint32_t v = 0; v < VOICES; v++) {
        clear(s->re[v], HALF);
        clear(s->im[v], HALF);
        move(s, r, v, ratio(s, v));
        gather(s, v);
        shift(r->out[v], r->out[v] + r->hop, r->hop);
        clear(r->out[v] + r->hop, r->hop);
    }
    y = transform(s, FRAME);
    for (uint32_t i = 0; i < 2u * r->hop; i++) {
        uint32_t k = (r->hop - i) & (FRAME - 1u); /* time runs backwards: this is the inverse */
        r->out[0][i] += r->fade[i] * y[2u * k];
        r->out[1][i] += r->fade[i] * y[2u * k + 1u];
    }
}

/* TRLC-LINKS: REQ-SND-836 */
static void lay_out(shifter *s)
{
    uint32_t used = 0;
    s->plan = fourier_lay_out(s->turns, SIZE);
    for (uint32_t k = 0; k < HALF; k++) {
        float angle = (TAU / (float)SIZE) * (float)k;
        s->root[2u * k] = cosf(angle);
        s->root[2u * k + 1u] = sinf(angle);
    }
    for (uint32_t i = 0; i < RANGES; i++) {
        range *r = &s->r[i];
        float bin = DSP_FS_F / (float)(SIZE << (i + 1u)); /* Hz */
        r->block = DSP_BLOCK >> (i + 1u);
        r->hop = HOP * r->block;
        r->bottom = plan[i].from / bin;
        r->top = plan[i].to / bin;
        r->low = (uint32_t)(0.8f * r->bottom);
        r->high = (uint32_t)(1.05f * r->top + 0.5f); /* 448 for the first range, which 1.05f misses by a hair */
        r->was = s->was + 2u * used;
        for (uint32_t v = 0; v < VOICES; v++)
            r->turn[v] = s->turn[v] + used;
        used += r->high; /* 950 of BINS in all */
        shape(r, plan[i].rise, plan[i].centre);
    }
}

/* Voices to the sides, the direct sound beside them; gains move over a block. */
/* TRLC-LINKS: REQ-SND-836 */
static void blend(shifter *s, float *const *in, float (*y)[DSP_BLOCK], float *const *out)
{
    float level = from_db(s->v[P_LEVEL]), side = s->side, shine = from_db(s->v[P_BRIGHT]);
    float w[VOICES] = {0.0f}, step[VOICES], dry = s->dry;
    float dry_step = (0.01f * s->v[P_DIRECT] * level - dry) / (float)DSP_BLOCK;
    const float side_step = (0.01f * s->v[P_SPREAD] - side) / (float)DSP_BLOCK;
    for (uint32_t v = 0; v < VOICES; v++) {
        w[v] = s->gain[v];
        step[v] = (0.01f * s->v[P_LEVEL1 + v] * level - w[v]) / (float)DSP_BLOCK;
    }
    for (uint32_t i = 0; i < DSP_BLOCK; i++) {
        float x[VOICES];
        for (uint32_t v = 0; v < VOICES; v++) {
            float low = s->treble[v] += SHELF * (y[v][i] - s->treble[v]);
            x[v] = (low + shine * (y[v][i] - low)) * (w[v] += step[v]);
        }
        dry += dry_step;
        side += side_step;
        out[0][i] = dry * in[0][i] + (1.0f + side) * x[0] + (1.0f - side) * x[1];
        out[1][i] = dry * in[1][i] + (1.0f - side) * x[0] + (1.0f + side) * x[1];
    }
    s->dry = dry;
    s->side = side;
    for (uint32_t v = 0; v < VOICES; v++)
        s->gain[v] = w[v];
}

/* TRLC-LINKS: REQ-SND-836 */
static int init(void *state)
{
    shifter *s = state;
    for (uint32_t i = 0; i < PARAMS; i++)
        s->v[i] = params[i].def;
    lay_out(s);
    return 1;
}

/* TRLC-LINKS: REQ-SND-836 */
static void param(void *state, uint32_t i, float v)
{
    shifter *s = state;
    s->v[i] = v;
}

/* Takes a block into every range. */
/* TRLC-LINKS: REQ-SND-836 */
static void listen(shifter *s, const float *left, const float *right)
{
    float x[DSP_BLOCK];
    for (uint32_t i = 0; i < DSP_BLOCK; i++)
        x[i] = 0.5f * (left[i] + right[i]);
    for (uint32_t i = 0; i < RANGES; i++) {
        range *r = &s->r[i];
        halve(s->down[i], x, 2u * r->block, x);
        shift(r->in + SIZE + ((s->tick - i) % HOP) * r->block, x, r->block);
    }
}

/* Adds up the ranges of voice v, from the lowest rate to the highest. */
/* TRLC-LINKS: REQ-SND-836 */
static void sing(shifter *s, uint32_t v, float *y)
{
    float low[DSP_BLOCK] = {0.0f};
    for (uint32_t i = RANGES; i-- > 0u;) {
        const range *r = &s->r[i];
        const float *x = r->out[v] + ((s->tick - i) % HOP) * r->block;
        for (uint32_t k = 0; k < r->block; k++)
            low[k] += x[k];
        for (uint32_t k = 0; k < 2u * r->block; k++)
            y[k] = 0.0f;
        twice(s->up[v][i], low, r->block, y);
        shift(low, y, 2u * r->block);
    }
}

/* TRLC-LINKS: REQ-SND-836 */
static void process(void *state, float *const *in, float *const *out, uint32_t n)
{
    shifter *s = state;
    float y[VOICES][DSP_BLOCK];
    range *r = &s->r[s->tick % HOP]; /* the one whose last hop has been played */
    (void)n; /* always DSP_BLOCK */
    frame(s, r);
    shift(r->in, r->in + r->hop, SIZE);
    listen(s, in[0], in[1]);
    for (uint32_t v = 0; v < VOICES; v++)
        sing(s, v, y[v]);
    s->tick++;
    blend(s, in, y, out);
}

/* TRLC-LINKS: REQ-SND-836 */
static void reset(void *state)
{
    shifter *s = state;
    for (uint32_t i = 0; i < RANGES; i++) {
        clear(s->r[i].in, SIZE + SPAN);
        for (uint32_t v = 0; v < VOICES; v++)
            clear(s->r[i].out[v], 2u * SPAN);
    }
}

const blk_class module_class = {
    .n_in = 2,
    .n_out = 2,
    .n_params = PARAMS,
    .params = params,
    .state_size = (uint32_t)sizeof(shifter),
    .init = init,
    .param = param,
    .process = process,
    .reset = reset,
};
