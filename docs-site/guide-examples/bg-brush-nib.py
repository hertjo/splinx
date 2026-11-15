import numpy as np
from splinx import draw as sx

# A calligraphic nib (an ellipse at 30 degrees, roundness 25 %) swept round a circle, built as brush/calli.rs builds
# it: each sample of the path is pushed out to the nib's support point in the normal direction on either side. The
# width across the path, 2 sqrt(a^2 (u.n)^2 + b^2 (v.n)^2), is plotted against the direction of travel on the right.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
ANG, ROUND, SIZE = 30.0, 0.25, 30.0
th = np.radians(ANG)
U = np.array([np.cos(th), -np.sin(th)])
V = np.array([-U[1], U[0]])
A, B = SIZE / 2, SIZE / 2 * ROUND


def support(d):
    du, dv = U @ d, V @ d
    den = max(np.sqrt((A * du) ** 2 + (B * dv) ** 2), 1e-12)
    return (U * (A * A * du) + V * (B * B * dv)) / den


def width(n):
    return 2 * np.sqrt(A ** 2 * (U @ n) ** 2 + B ** 2 * (V @ n) ** 2)


cx, cy, R = 140, 125, 80
s = np.linspace(0, 2 * np.pi, 360, endpoint=False)
P = np.c_[cx + R * np.cos(s), cy + R * np.sin(s)]
T = np.c_[-np.sin(s), np.cos(s)]
N = np.c_[-T[:, 1], T[:, 0]]
left = np.array([p + support(n) for p, n in zip(P, N)])
right = np.array([p + support(-n) for p, n in zip(P, N)])


def nib(c):
    a = np.linspace(0, 2 * np.pi, 60)
    return np.array([c + A * np.cos(x) * U + B * np.sin(x) * V for x in a])


with sx.doc("bg-brush-nib", 640, 260):
    sx.multi([left, right[::-1]], closed=True, fill="#C8D2F5", stroke=None)
    sx.poly(P, closed=True, stroke=INK, width=0.8, fill=None, dash=[3, 3])
    for k in (0, 90, 180, 270):
        sx.poly(nib(P[k]), closed=True, fill=None, stroke=ORANGE, width=1.2)
    sx.text("nib at 30°, roundness 25 %", cx, 248, 13, DIM, anchor="center")
    # the width against the direction of travel
    x0, y0, w, h = 330, 30, 280, 170
    sx.line(x0, y0 + h, x0 + w, y0 + h, stroke=DIM, width=0.9)
    sx.line(x0, y0, x0, y0 + h, stroke=DIM, width=0.9)
    phi = np.linspace(0, 360, 361)
    ws = [width(np.array([-np.sin(np.radians(f)), -np.cos(np.radians(f))])) for f in phi]
    Y = lambda v: y0 + h - h * v / 32
    sx.poly(np.c_[x0 + w * phi / 360, Y(np.array(ws))], stroke=BLUE, width=1.8, fill=None)
    for v in (0, 2 * B, 2 * A):
        sx.line(x0 - 4, Y(v), x0, Y(v), stroke=DIM, width=0.9)
    sx.tex(r"$2b$", x0 - 8, Y(2 * B), 13, DIM, anchor="right", valign="middle")
    sx.tex(r"$2a$", x0 - 8, Y(2 * A), 13, DIM, anchor="right", valign="middle")
    for f in (0, 90, 180, 270, 360):
        sx.text(f"{f}°", x0 + w * f / 360, y0 + h + 20, 13, DIM, anchor="center")
    sx.text("direction of travel", x0 + w / 2, 248, 13, DIM, anchor="center")
