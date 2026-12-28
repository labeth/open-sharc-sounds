# ENGMODEL-OWNER-UNIT: FU-SND-REF
"""Degree-4 minimax-ish fits on [0, 1) for the DSP log2/exp2 (sound_ref::fx):
log2(1 + m) ~ p(m) with p(0) = 0, p(1) = 1; 2^f ~ q(f) with q(0) = 1, q(1) = 2.
Weighted least squares (Lawson iterations), endpoint values forced."""
import numpy as np


# TRLC-LINKS: REQ-SND-101
def fit(fun, ends, it=60):
    c0, c1 = ends
    x = np.linspace(0, 1, 4001); y = fun(x); w = np.ones_like(x)
    for _ in range(it):
        # unknowns a1..a3, a4 = c1 - c0 - a1 - a2 - a3 (forces p(1) = c1)
        A = np.stack([x - x**4, x**2 - x**4, x**3 - x**4], 1)
        b = y - c0 - (c1 - c0) * x**4
        s = np.linalg.lstsq(A * np.sqrt(w)[:, None], b * np.sqrt(w), rcond=None)[0]
        a = [c0, s[0], s[1], s[2], c1 - c0 - s.sum()]
        e = np.abs(sum(a[k] * x**k for k in range(5)) - y)
        w = w * (e / e.max() + 1e-6); w /= w.sum()
    return a, e.max()
a, e = fit(lambda m: np.log2(1 + m), (0.0, 1.0)); print("log2", [float("%.8g" % v) for v in a], "err %.2e" % e)
a, e = fit(lambda f: 2.0**f, (1.0, 2.0)); print("exp2", [float("%.8g" % v) for v in a], "relerr~ %.2e" % (e))
