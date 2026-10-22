"""The Dirichlet distribution on the simplex Δ², as vector iso-bands on a ternary plot. With α = (6, 6, 6) the mass
gathers round the centre; at α = (1, 1, 1) it is uniform; below one it is pushed out to the edges and corners,
the regime of sparse probability vectors; a lopsided α leans towards one vertex.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/dirichlet_ternary.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
T = sp.Ternary(240, 150, 230, labels=("$e_1$", "$e_2$", "$e_3$"), grid=4)
alpha = sx.Value([6.0, 6.0, 6.0])


def bands():
    d = sp.Dirichlet(alpha())
    T.bands(lambda p: d.pdf(p), levels=9, n=64)
    T.points(d.mean[None], r=2.6, color=t.ink)


def readout():
    a = alpha()
    x = 24 + sx.decimal(a[0], 24, 32, 11, 2, t.ink, prefix=r"$\alpha = ($", suffix="$,$")
    x += sx.decimal(a[1], x + 4, 32, 11, 2, t.ink, suffix="$,$") + 4
    sx.decimal(a[2], x + 4, 32, 11, 2, t.ink, suffix="$)$")


sx.background(t.bg)
sx.add(bands, T, readout)
sx.wait(0.6)
sx.play(alpha.to([1.0, 1.0, 1.0]), duration=2.5, ease="in_out")
sx.wait(0.4)
sx.play(alpha.to([0.45, 0.45, 0.45]), duration=2.5, ease="in_out")
sx.wait(0.4)
sx.play(alpha.to([4.0, 1.2, 0.6]), duration=2.5, ease="in_out")
sx.wait(0.6)
sx.Anim("dirichlet_ternary", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
