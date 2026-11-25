import os

import numpy as np

from splinx import draw as sx
from splinx.anim import keys, space

# A glTF file's numbers (X, Y, Z: y up, z to the front) read on the stage's axes (x, y down the page to the front,
# z up), and A = [[1,0,0],[0,0,1],[0,1,0]] applied to them over time: M(s) = (1 − s) I + s A for s from 0 to 1 and
# back. The coloured arrows are M(s) applied to the file's axes; the triangle's corners are glTF counter-clockwise
# seen from its front, and its orange normal is (b − a) × (c − a) of the corners as they stand: it shrinks to nothing
# at s = ½, where M is flat, and comes out on the other side. Under it, det M(s) = 1 − 2s against time.
INK, DIM, FAINT, RED, GREEN, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#E03131", "#2B8A3E", "#3B5BDB", "#E8590C"
W, H, U = 640, 470, 100
O = np.array([200.0, 165.0, 0.0])
A = np.array([[1, 0, 0], [0, 0, 1], [0, 1, 0]], float)
T = 6.0
# s(t): held, swept over 2 s, held, swept back
S_KEYS = [(0.0, 0.0), (1.0, 0.0), (2.8, 1.0), (4.0, 1.0), (5.8, 1.0 - 1e-9), (5.8, 0.0)]
SEG = [(1.0, 2.8, 0.0, 1.0), (4.0, 5.8, 1.0, 0.0)]


def label(text, at, col):
    """A native text object (a scene member), centred on the point."""
    ses = sx.session()
    i = ses.ex("text.create", x=at[0] - 4.5, y=at[1] + 5, text=text, size=15)["id"]
    ses.ex("paint.setFill", ids=[i], color=col)
    return i


def M(s):
    return (1 - s) * np.eye(3) + s * A


def P(p):
    """Numbers to a scene point: x, y on the page, z up off it."""
    q = O + U * np.asarray(p, float) * [1, 1, 1]
    return [float(q[0]), float(q[1]), float(q[2])]


a, b, c = np.array([1.3, 0.15, 0.6]), np.array([2.1, 0.15, 0.6]), np.array([1.7, 0.85, 0.6])
TIMES = [0.0, 1.0, 2.8, 4.0, 5.8]
SVAL = [0.0, 0.0, 1.0, 1.0, 0.0]

with sx.doc("bg-import-axes", W, H):
    s = sx.session()
    anchor = sx.circle(O[0], O[1], 3, fill=INK, stroke=None)
    fixed, tips = [], []
    for k, lab in enumerate("xyz"):
        e = np.eye(3)[k] * 1.55
        t = label(lab, P(e), DIM)
        fixed.append((t, P(e)[2]))
    for k, (lab, col) in enumerate((("X", RED), ("Y", GREEN), ("Z", BLUE))):
        e = np.eye(3)[k] * 1.15
        t = label(lab, P(e), col)
        tips.append((t, e))
    stage = space.scene([anchor] + [t for t, _ in fixed] + [t for t, _ in tips], tilt=62, turn=-28, perspective=20)
    for t, z in fixed:
        space.place(t, z=z, face=True)
    for t, e in tips:
        space.place(t, z=P(e)[2], face=True)
    # the stage's own axes, fixed
    for k in range(3):
        space.line([P((0, 0, 0)), P(np.eye(3)[k] * 1.45)], width=0.9, color=DIM, dash=[3, 3], scene=stage)
    # the file's axes and the triangle under M(s): every point is linear in s, so keys at the sweep's ends suffice
    lines = []
    for k, col in enumerate((RED, GREEN, BLUE)):
        e = np.eye(3)[k]
        lid = space.line([P((0, 0, 0)), P(e)], width=2.4, color=col, scene=stage)
        lines.append((lid, [np.zeros(3), e]))
    for tip, e in tips:
        for t, sv in zip(TIMES, SVAL):
            q = M(sv) @ e
            keys.key(tip, "x", t, U * (q[0] - e[0]), ease="linear")
            keys.key(tip, "y", t, U * (q[1] - e[1]), ease="linear")
            keys.key(tip, "z", t, P(q)[2], ease="linear")
    tri = [a, b, c, a]
    lid = space.line([P(p) for p in tri], width=1.8, color=INK, scene=stage)
    lines.append((lid, tri))
    # the winding: an arc of arrows round the centroid, in the triangle's plane
    g = (a + b + c) / 3
    arc = [g + 0.17 * np.array([np.cos(th), np.sin(th), 0]) for th in np.linspace(0.3, 2 * np.pi - 0.5, 16)]
    head = [arc[-1] + 0.07 * np.array([np.cos(2 * np.pi - 0.5 - 2.3), np.sin(2 * np.pi - 0.5 - 2.3), 0]), arc[-1],
            arc[-1] + 0.07 * np.array([np.cos(2 * np.pi - 0.5 - 0.9), np.sin(2 * np.pi - 0.5 - 0.9), 0])]
    for pts in (arc, head):
        lid = space.line([P(p) for p in pts], width=1.3, color=BLUE, scene=stage)
        lines.append((lid, pts))
    for lid, pts in lines:
        for i, p in enumerate(pts):
            for t, sv in zip(TIMES, SVAL):
                q = P(M(sv) @ p)
                for k in range(3):
                    keys.key(lid, f"effect:threeD.line:/points/{i}/{k}", t, q[k], ease="linear")
    # the normal of the triangle as it stands: quadratic in s, keyed every 0.1 s
    nid = space.line([P(g), P(g + (0, 0, 1))], width=2.2, color=ORANGE, scene=stage)
    for t in np.round(np.arange(0, T + 1e-9, 0.1), 3):
        sv = float(np.interp(t, TIMES, SVAL))
        Mg = M(sv)
        n = np.cross(Mg @ (b - a), Mg @ (c - a))
        n = n / 0.56 * 0.55
        for i, p in enumerate((Mg @ g, Mg @ g + n)):
            q = P(p)
            for k in range(3):
                keys.key(nid, f"effect:threeD.line:/points/{i}/{k}", float(t), q[k], ease="linear")
    # under the scene: det M(s) = 1 − 2s against time, with the time now
    x0, x1, yb, hh = 90, 560, 432, 32
    X = lambda t: x0 + (x1 - x0) * t / T
    Y = lambda d: yb - hh - hh * d
    sx.line(x0, Y(0), x1, Y(0), stroke=FAINT, width=0.8)
    sx.poly([(X(t), Y(1 - 2 * float(np.interp(t, TIMES, SVAL)))) for t in np.linspace(0, T, 200)], stroke=INK, width=1.6)
    for d in (1, 0, -1):
        sx.text(f"{d:g}", x0 - 8, Y(d), 11, DIM, anchor="right", valign="middle")
    sx.tex(r"$\det M$", x0 - 30, Y(1) - 14, 12, INK)
    for t in range(0, 7):
        sx.text(f"{t} s", X(t), yb + 16, 10, DIM, anchor="center")
    now = sx.line(X(0), Y(1) - 6, X(0), Y(-1) + 6, stroke=ORANGE, width=1.4)
    dot = sx.circle(X(0), Y(1), 4, fill=ORANGE, stroke="#FFFFFF", width=1.2)
    keys.key([now, dot], "x", 0, 0, ease="linear")
    keys.key([now, dot], "x", T, X(T) - X(0), ease="linear")
    for t, sv in zip(TIMES, SVAL):
        keys.key(dot, "y", t, Y(1 - 2 * sv) - Y(1), ease="linear")
    s.ex("anim.settings", duration=T, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "bg-import-axes.mp4"), scale=2)
