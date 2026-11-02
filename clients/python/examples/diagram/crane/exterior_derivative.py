"""The discrete exterior derivative (Discrete Differential Geometry: An Applied Introduction, §4.8.3, Figure on
p. 82), redrawn and animated. A discrete 1-form is a number on each oriented edge; its exterior derivative puts on
each triangle the sum round its boundary, each edge counted + where it agrees with the triangle's orientation and −
where it doesn't (Stokes):  (dα̂)₁ = α̂₁ + α̂₂ + α̂₃,  (dα̂)₂ = α̂₄ + α̂₅ − α̂₂.  The edge values fly into the faces.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/exterior_derivative.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 720
INK, FILL, ACCENT, NEG = "#151515", "#D2D4EA", "#3B3FA8", "#B23A48"
S, X0, Y0 = 4.0, 600, 400
PAGE = {"l": (386, 463), "t": (468, 415), "r": (550, 463), "b": (468, 510)}
V = {k: np.array([X0 + (x - 468) * S, Y0 + (y - 463) * S]) for k, (x, y) in PAGE.items()}
EDGES = {1: ("l", "t"), 2: ("t", "b"), 3: ("b", "l"), 4: ("t", "r"), 5: ("r", "b")}   # as oriented on the page
VALUES = {1: 2, 2: -1, 3: 3, 4: 1, 5: 4}
FACES = {1: (("l", "t", "b"), {1: +1, 2: +1, 3: +1}), 2: (("t", "r", "b"), {4: +1, 5: +1, 2: -1})}

build, orient, values, sum1, sum2 = (sx.Value(0.0) for _ in range(5))


def mid(e):
    a, b = (V[v] for v in EDGES[e])
    return (a + b) / 2


def centre(f):
    return np.mean([V[v] for v in FACES[f][0]], axis=0)


def label_at(e):
    """Where an edge's label sits: off its middle, away from the rhombus' centre."""
    m = mid(e)
    d = m - (V["l"] + V["r"]) / 2
    if e == 2:
        return m + [26, 80]
    return m + d / np.linalg.norm(d) * 46


def value_at(e):
    """Where an edge's number sits: further out than its label."""
    m = mid(e)
    if e == 2:
        return np.array([m[0], V["b"][1] + 40])
    d = m - (V["l"] + V["r"]) / 2
    return m + d / np.linalg.norm(d) * 92 + [0, 6 if m[1] > Y0 else -6]


def circulation(c, r=34, alpha=1.0):
    """The book's little circular arrow (clockwise on the page)."""
    t = np.linspace(np.radians(-60), np.radians(230), 40)
    P = c + r * np.c_[np.cos(t), np.sin(t)]
    sx.poly(P, stroke=INK, width=2.2, opacity=100 * alpha)
    sx.arrow(P[-3], P[-1], INK, 2.2, head=11)


def figure():
    g = build()
    sx.poly(np.array([V[k] for k in "ltrb"]), closed=True, fill=FILL, stroke=INK, width=1.8, opacity=100 * min(1, g * 1.5))
    if g < 0.6:
        return
    sx.line(*V["t"], *V["b"], stroke=INK, width=1.8)
    for v in V.values():
        sx.circle(v[0], v[1], 6, fill=INK, stroke=None)
    o = orient()
    if o <= 0:
        return
    for e, (a, b) in EDGES.items():   # the edges' orientations: a head at each middle
        u = (V[b] - V[a]) / np.linalg.norm(V[b] - V[a])
        m = mid(e)
        sx.arrow(m - u * 12, m + u * 12, INK, 2.2, head=12)
        sx.tex(f"$e_{e}$", *label_at(e), 30, INK, anchor="center", valign="middle")
    for f in (1, 2):
        c = centre(f) + ([-20, -26] if f == 1 else [20, -26])
        circulation(c, alpha=min(1, o * 2))
        sx.tex(rf"$\sigma_{f}$", c[0], c[1], 30, INK, anchor="center", valign="middle")


def numbers():
    v = values()
    if v <= 0:
        return
    for e, x in VALUES.items():   # the 1-form: a number on each edge, until it flies off
        gone = sum2() > 0 if e == 2 else (e in FACES[1][1] and sum1() > 0) or (e in FACES[2][1] and sum2() > 0)
        if gone:   # (e₂ is read by both faces: it stays until the second)
            continue
        p = value_at(e)
        sx.tex(rf"$\hat\alpha_{e} = {x}$", p[0], p[1], 24, ACCENT, anchor="center", valign="middle")
    for f, s in ((1, sum1()), (2, sum2())):
        if s <= 0:
            continue
        target = np.array([V["b"][0] + (-200 if f == 1 else 200), V["b"][1] + 92])
        k = min(1.0, s / 0.75)
        e2 = k * k * (3 - 2 * k)
        total = 0
        for e, sign in FACES[f][1].items():
            p0 = value_at(e)
            p = p0 + (target - p0) * e2
            val = sign * VALUES[e]
            total += val
            if s < 0.999:
                col = NEG if sign < 0 else ACCENT
                sx.tex(rf"${'+' if val >= 0 else '-'}{abs(val)}$", p[0], p[1], 24, col, anchor="center", valign="middle")
        if s > 0.75:
            sx.tex(rf"$(\hat d\hat\alpha)_{f} = {total}$", target[0], target[1], 26, INK, anchor="center",
                   valign="middle", bg="#FFFFFF")


def text():
    sx.text("4.8.3  Discrete Exterior Derivative", 60, 60, 24, INK)
    if sum1() > 0:
        sx.tex(r"$(\hat d\hat\alpha)_1 = \hat\alpha_1 + \hat\alpha_2 + \hat\alpha_3$", 60, 140, 26, INK)
    if sum2() > 0:
        sx.tex(r"$(\hat d\hat\alpha)_2 = \hat\alpha_4 + \hat\alpha_5 - \hat\alpha_2$", 60, 190, 26, INK)
        sx.text("e₂ runs against σ₂: it counts −", 60, 240, 16, NEG)


sx.background("#FFFFFF")
sx.add(figure, numbers, text)
sx.play(build.to(1.0), duration=1.4, ease="in_out_sine", label="two triangles")
sx.play(orient.to(1.0), duration=1.0, ease="out_cubic", label="oriented edges and faces (the figure)")
sx.wait(1.0)
sx.play(values.to(1.0), duration=0.8, label="a discrete 1-form: a number per edge")
sx.wait(0.8)
sx.play(sum1.to(1.0), duration=2.4, ease="linear", label="(dα)₁: round σ₁")
sx.wait(0.6)
sx.play(sum2.to(1.0), duration=2.4, ease="linear", label="(dα)₂: round σ₂, e₂ backwards")
sx.wait(2.0)
sx.Anim("crane_exterior_derivative", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
