"""Pythagoras by rearrangement: four copies of a right triangle in a square of side a + b leave a tilted square c²
uncovered; slide and turn them, without overlapping, and they leave a² and b² instead. So c² = a² + b².

Run from the app's Script panel to watch it on the timeline, or: python examples/math/pythagoras_rearrangement.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
a, b = 1.2, 2.0
L = a + b
# each triangle as (right angle, end of leg a, end of leg b): around the tilted square, then in the two rectangles
START = [[(0, 0), (a, 0), (0, b)], [(L, 0), (L, a), (a, 0)], [(L, L), (b, L), (L, a)], [(0, L), (0, b), (b, L)]]
END = [[(0, a), (a, a), (0, L)], [(L, 0), (L, a), (a, 0)], [(a, a), (a, 0), (L, a)], [(a, L), (0, L), (a, a)]]
COLS = [t.sky, t.violet, t.lilac, t.deep]
P = sx.Plot(420, 40, 460, 460, (-0.2, L + 0.2), (-0.2, L + 0.2))
s = sx.Value(0.0)


def rigid(S, E, u):
    """S moved towards E by a rotation about its centroid and a translation (same shape and handedness)."""
    S, E = np.array(S, float), np.array(E, float)
    ang = lambda T: np.arctan2(*(T[1] - T[0])[::-1])  # noqa: E731
    d = (ang(E) - ang(S) + np.pi) % (2 * np.pi) - np.pi
    cs, ce = S.mean(0), E.mean(0)
    c, sn = np.cos(d * u), np.sin(d * u)
    R = np.array([[c, -sn], [sn, c]])
    return (S - cs) @ R.T + cs + (ce - cs) * u


def figure():
    u = s()  # already eased by the play
    sq = np.array([(0, 0), (L, 0), (L, L), (0, L)])
    sx.poly(np.c_[P.X(sq[:, 0]), P.Y(sq[:, 1])], True, fill="#141238", stroke=t.soft, width=1.2)
    for k, (S, E, col) in enumerate(zip(START, END, COLS)):
        uk = float(np.clip((u - 0.22 * k) / 0.34, 0.0, 1.0))  # one after another (destinations overlap starts, so some pass over others)
        T = rigid(S, E, sx.ease("smooth")(uk))
        sx.poly(np.c_[P.X(T[:, 0]), P.Y(T[:, 1])], True, fill=col, stroke=t.ink, width=1.0, opacity=92)
    if u < 0.05:
        sx.tex("$c^2$", float(P.X(L / 2)), float(P.Y(L / 2)) + 10, 30, t.ink, "center")
    if u > 0.95:
        sx.tex("$a^2$", float(P.X(a / 2)), float(P.Y(a / 2)) + 9, 26, t.ink, "center")
        sx.tex("$b^2$", float(P.X(a + b / 2)), float(P.Y(a + b / 2)) + 10, 30, t.ink, "center")


def caption():
    sx.tex(r"$c^2 = a^2 + b^2$", 40, 100, 32, t.ink)
    sx.text("the same four triangles, rearranged", 42, 145, 15, t.lilac)


sx.background(t.bg)
sx.add(figure, caption)
sx.wait(1.2)
sx.play(s.to(1.0), duration=4, label="rearrange")
sx.wait(1.5)
sx.play(s.to(0.0), duration=3, label="and back")
sx.wait(0.8)
sx.Anim("pythagoras_rearrangement", W, H, fps=30, loop=True).mp4()   # from the app's Script panel: also its timeline
