"""Ulam's spiral: the numbers 1, 2, 3, … wound outward on a square grid, the primes lit. Diagonal lines appear:
quadratic polynomials like 4n² − 2n + 41 are unusually rich in primes.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/ulam_spiral.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
N = 201 ** 2
xy = sm.ulam(N)
prime = sm.is_prime(np.arange(1, N + 1))
u = sx.Value(0.0)


SIDE = 201
INDEX = ((SIDE // 2 - xy[:, 1]) * SIDE + (SIDE // 2 + xy[:, 0])).astype(int)   # each number's cell in the image
LIT = np.array([30, 170, 243], np.uint8)


def grid():
    n = max(1, int(N * u() ** 2))
    img = np.zeros((SIDE * SIDE, 3), np.uint8)
    img[:] = (11, 10, 40)
    img[INDEX[:n]] = (24, 22, 72)                     # numbers reached so far: a faint square
    on = INDEX[:n][prime[:n]]
    img[on] = LIT                                     # primes lit
    side = 500
    sx.image(img.reshape(SIDE, SIDE, 3), 480 - side / 2 + 120, 270 - side / 2, side, side, "ulam", smooth=False)


def caption():
    n = max(1, int(N * u() ** 2))
    sx.text("Ulam spiral", 40, 70, 24, t.ink)
    sx.text(f"1 … {n:,}", 40, 104, 16, t.lilac)
    sx.text(f"{int(prime[:n].sum()):,} primes", 40, 130, 16, t.sky)


sx.background(t.bg)
sx.add(grid, caption)
sx.play(u.to(1.0), duration=12, ease="linear", label="wind out")
sx.wait(1.5)
sx.Anim("ulam_spiral", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
