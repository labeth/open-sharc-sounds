# ENGMODEL-OWNER-UNIT: FU-SND-REF
"""Fit the DSP tanh: tanh(x) ~ x P(x^2) / Q(x^2) on [0, c], clipped to +-1 beyond c.

Linearised weighted least squares (Loeb's denominator reweighting) with Lawson's
minimax reweighting. Prints, per (deg P, deg Q), the clip c with the smallest max abs error
over all x and the coefficients p0.., q1.. (q0 = 1).
"""
import sys

import numpy as np


# TRLC-LINKS: REQ-SND-101
def fit(degrees, c, iters=40):
    npp, nq = degrees
    x = np.linspace(1e-4, c, 1500); y = np.tanh(x); X2 = x * x
    w = np.ones_like(x); Q = np.ones_like(x)
    for _ in range(iters):
        A = np.hstack([np.stack([x * X2**k for k in range(npp + 1)], 1),
                       np.stack([-y * X2**k for k in range(1, nq + 1)], 1)])
        sw = np.sqrt(w) / np.abs(Q)
        sol = np.linalg.lstsq(A * sw[:, None], y * sw, rcond=None)[0]
        P = sum(cp * x * X2**k for k, cp in enumerate(sol[:npp + 1]))
        Q = 1 + sum(cq * X2**(k + 1) for k, cq in enumerate(sol[npp + 1:]))
        e = np.abs(P / Q - y); w = w * (e / e.max() + 1e-6); w /= w.sum()
    return sol

# TRLC-LINKS: REQ-SND-101
def err(sol, npp, c):
    xx = np.linspace(0, 12, 60001); xc = np.minimum(xx, c); X2 = xc * xc
    P = sum(cp * xc * X2**k for k, cp in enumerate(sol[:npp + 1]))
    Q = 1 + sum(cq * X2**(k + 1) for k, cq in enumerate(sol[npp + 1:]))
    return np.max(np.abs(np.clip(P / Q, -1, 1) - np.tanh(xx)))

for npp, nq in [(2, 2), (3, 2), (3, 3)]:
    best = None
    for c in np.linspace(3.5, 9.0, 23):
        s = fit((npp, nq), c)
        e = err(s, npp, c)
        if best is None or e < best[0]:
            best = (e, c, s)
    print(npp, nq, "err %.2e clip %.3f" % (best[0], best[1]), [float("%.9g" % v) for v in best[2]])
    sys.stdout.flush()
