# ENGMODEL-OWNER-UNIT: FU-SND-REF
"""Odd polynomial for sin(2 pi x) on |x| <= 0.25 (the FM operators fold the phase there):
c1 x + c3 x^3 + ... + c9 x^9, weighted least squares iterated towards minimax."""
import numpy as np

x = np.linspace(0, 0.25, 4001); y = np.sin(2 * np.pi * x); w = np.ones_like(x)
A = np.stack([x**k for k in (1, 3, 5, 7, 9)], 1)
for _ in range(50):
    c = np.linalg.lstsq(A * np.sqrt(w)[:, None], y * np.sqrt(w), rcond=None)[0]
    e = np.abs(A @ c - y); w = w * (e / e.max() + 1e-6); w /= w.sum()
print([float("%.9g" % v) for v in c], "max err %.2e" % e.max())
