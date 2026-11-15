import numpy as np
from splinx import draw as sx
from splinx.annotate import _brace_points, _taper

# A brace as Splinx builds it: its centre line from four quarter turns (blue: from each end down to half depth,
# orange: from half depth into the tip) joined by straight runs; the thickness profile along it,
# t = w sin^0.7(pi phi) with a sharpened tip; and the filled brace that results.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
L, D, N = 300.0, 44.0, 24
P = _brace_points(L, D, N)
r = min(D / 2, L / 4)
ox, oy = 40, 34
T = lambda q: [(ox + a, oy + b) for a, b in q]

with sx.doc("bg-brace-shape", 680, 256):
    # centre line: arcs and runs
    left = P[: 2 * N]
    right = P[2 * N - 1:]
    for part in (left, right[::-1]):
        sx.poly(T(part[:N]), stroke=BLUE, width=2.0)
        sx.poly(T(part[N - 1:N + 1]), stroke=DIM, width=1.2)
        sx.poly(T(part[N:]), stroke=ORANGE, width=2.0)
    # dimensions
    sx.line(ox, oy - 14, ox + L, oy - 14, stroke=DIM, width=0.8)
    for xx in (ox, ox + L):
        sx.line(xx, oy - 18, xx, oy - 10, stroke=DIM, width=0.8)
    sx.tex("$L$", ox + L / 2, oy - 20, 13, INK, anchor="center")
    sx.line(ox + L + 16, oy, ox + L + 16, oy + D, stroke=DIM, width=0.8)
    for yy in (oy, oy + D):
        sx.line(ox + L + 12, yy, ox + L + 20, yy, stroke=DIM, width=0.8)
    sx.tex("$d$", ox + L + 24, oy + D / 2, 13, INK, valign="middle")
    sx.line(ox, oy + D / 2 + 6, ox + r, oy + D / 2 + 6, stroke=INK, width=0.8)
    sx.tex("$r$", ox + r / 2, oy + D / 2 + 22, 13, INK, anchor="center")
    sx.text("tip", ox + L / 2, oy + D + 18, 13, DIM, anchor="center")

    # thickness profile
    px, py, pw, ph = 420, 24, 230, 70
    s = np.linspace(0, 1, 301)
    phi = np.where(s <= 0.5, s / 0.5, (1 - s) / 0.5)
    t = np.sin(np.pi * phi) ** 0.7
    t2 = np.sin(np.pi * phi)
    sx.line(px, py + ph, px + pw, py + ph, stroke=INK, width=0.9)
    sx.line(px, py + ph, px, py - 4, stroke=INK, width=0.9)
    sx.poly([(px + pw * a, py + ph * (1 - b)) for a, b in zip(s, t2)], stroke=DIM, width=1.0, dash=[3, 2])
    sx.poly([(px + pw * a, py + ph * (1 - b)) for a, b in zip(s, t)], stroke=BLUE, width=1.6)
    sx.tex(r"$t/w$", px - 6, py + 2, 13, INK, anchor="right", valign="middle")
    sx.tex(r"$s$", px + pw + 6, py + ph, 13, INK, valign="middle")
    sx.text("end", px, py + ph + 18, 13, DIM, anchor="center")
    sx.text("tip", px + pw / 2, py + ph + 18, 13, DIM, anchor="center")
    sx.text("end", px + pw, py + ph + 18, 13, DIM, anchor="center")
    sx.line(px + 10, py + ph + 44, px + 34, py + ph + 44, stroke=BLUE, width=1.6)
    sx.tex(r"$\sin^{0.7}(\pi\phi)$", px + 40, py + ph + 44, 13, INK, valign="middle")
    sx.line(px + 140, py + ph + 44, px + 164, py + ph + 44, stroke=DIM, width=1.0, dash=[3, 2])
    sx.tex(r"$\sin(\pi\phi)$", px + 170, py + ph + 44, 13, INK, valign="middle")

    # the filled brace, wide so its taper shows
    Q = _brace_points(560, 36)
    F = _taper(Q, 9.0)
    sx.poly([(60 + a, 176 + b) for a, b in F], closed=True, fill=INK, stroke=None)
    sx.text("filled, w = 9 pt", 340, 246, 13, DIM, anchor="center")
