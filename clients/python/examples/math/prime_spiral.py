"""The primes in polar coordinates: each prime p at radius p and angle p radians. Close in they curl into spiral
arms; zoomed out further the arms straighten into rays (280 of them: 710/113 is very close to 2π, and primes avoid
most of the residues mod 710).

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prime_spiral.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
p = sm.primes(1_200_000)
xy = sm.polar_spiral(p)
u = sx.Value(0.0)


def view():
    r = 80 * (600_000 / 80) ** u()                   # the window's half height: exponential zoom out
    P = sx.Plot(0, 0, W, H, (-r * W / H, r * W / H), (-r, r))
    inside = np.abs(xy[:, 1]) < r * 1.05
    size = max(0.7, 2.6 - 2.2 * u())
    P.dots(xy[inside, 0], xy[inside, 1], r=size, col=t.sky)


def caption():
    sx.rect(24, 24, 300, 92, radius=10, fill=t.panel, stroke=None, opacity=85)
    sx.tex(r"$p \;\mapsto\; (r, \theta) = (p, p)$", 40, 64, 22, t.ink)
    r = 80 * (600_000 / 80) ** u()
    sx.text(f"primes up to {int(r * W / H):,}", 42, 100, 15, t.lilac)


sx.background(t.bg)
sx.add(view, caption)
sx.play(u.to(1.0), duration=14, ease="smooth", label="zoom out")
sx.wait(1.0)
sx.Anim("prime_spiral", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
