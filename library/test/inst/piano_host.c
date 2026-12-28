/* ENGMODEL-OWNER-UNIT: FU-SND-LIBRARY */
/* SPDX-License-Identifier: GPL-3.0-or-later
 * One part of a grand piano on the PC with a look at its strings, for test_piano_energy.py. */
#include "module_host.c"

/* What a mode y += d, d = a d - b y holds: the square of the radius of its turn, whatever its phase. Its last value was
 * y - d; a = r^2 and b = 1 + r^2 - 2 r cos(w). TRLC-LINKS: REQ-SND-881 */
static double mode_energy(double y, double d, double a, double b)
{
    double r = sqrt(a);
    double turn = (1.0 + a - b) / (2.0 * r);
    double side = r * (y - d) - y * turn;
    return y == 0.0 && d == 0.0 ? 0.0 : y * y + side * side / (1.0 - turn * turn);
}

/* TRLC-LINKS: REQ-SND-881 */
static double energy_of(const float *y, const float *d, const float *a, const float *b, uint32_t n)
{
    double sum = 0.0;
    uint32_t i;
    for (i = 0u; i < n; i++) sum += mode_energy(y[i], d[i], a[i], b[i]);
    return sum;
}

/* TRLC-LINKS: REQ-SND-881 */
uint32_t piano_voices(void) { return VOICES; }

/* The energy of every voice, less than 0 while a stroke is being set up in it; then that of the listening strings.
 * TRLC-LINKS: REQ-SND-881 */
void piano_energies(const piano *g, double *out)
{
    uint32_t i;
    for (i = 0u; i < VOICES; i++) {
        const string_voice *v = &g->v[i];
        out[i] = is_being_set(g, i) ? -1.0 : energy_of(v->y, v->d, v->a, v->b, v->n);
    }
    out[VOICES] = 0.0;
#if helix_part
    out[VOICES] = energy_of(g->s.y, g->s.d, g->s.a, g->s.b, HALO);
#endif
}
