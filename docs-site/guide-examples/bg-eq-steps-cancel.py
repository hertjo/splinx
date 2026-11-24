import re

import numpy as np

from splinx import draw as sx
from splinx.tex import xform

# Figure style v2: rows that share one time axis (the share of one step), frames of the object itself, short labels.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
BLUE, ORANGE, GREEN, PLUM, TEAL = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8", "#0C8599"
WHITE = "#FFFFFF"
NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")


class TimeRows:
    def __init__(self, x0, x1, t0, t1):
        self.x0, self.x1, self.t0, self.t1 = x0, x1, t0, t1

    def x(self, t):
        return self.x0 + (np.asarray(t, float) - self.t0) / (self.t1 - self.t0) * (self.x1 - self.x0)

    def label(self, y, text, col=DIM):
        sx.text(text.upper(), self.x0 - 14, y + 4, 9.5, col, anchor="right", weight="bold", tracking=1.1)

    def axis(self, y, ticks, fmt="{:g}"):
        sx.line(self.x0, y, self.x1, y, stroke=FAINT, width=1)
        for t in ticks:
            sx.line(float(self.x(t)), y, float(self.x(t)), y + 4, stroke=FAINT, width=1)
            sx.text(fmt.format(t), float(self.x(t)), y + 17, 10, DIM, anchor="center")


def point(x, y, col=BLUE, r=4.2):
    sx.circle(x, y, r, fill=col, stroke=WHITE, width=1.6)


def bbox(d):
    v = [float(n) for n in NUM.findall(d)]
    return min(v[0::2]), min(v[1::2]), max(v[0::2]), max(v[1::2])


W, H = 1180, 470
with sx.doc("bg-eq-steps-cancel", W, H):
    A, B = r"\frac{\cancel{3}(x + 2)}{\cancel{3}y}", r"\frac{x + 2}{y}"
    SHARES = [i / 60 for i in range(61)]
    m = sx.session().ex("equation.match", a=A, b=B, frames=SHARES, strikeColor=ORANGE)
    frames = {round(f["at"], 4): f["runs"] for f in m["frames"]}
    pairs = m["pairs"]
    struck = [i for i, p in enumerate(pairs) if p["motion"] == "cancel"]
    stays = [i for i, p in enumerate(pairs) if p["motion"] == "move" and p["aText"] == "x"]


    def draw_frame(runs, x, y, scale):
        for r in runs:
            sx.session().queue("path.create", d=xform(r["d"], scale, 0, 0, scale, x, y), closed=True,
                               appearance={"fill": r.get("color") or INK, "stroke": None, "opacity": 100 * r["opacity"]})


    T = TimeRows(160, 1100, 0, 1)
    sx.text("a", 18, 32, 16, INK, weight="bold")
    fy, fw, fh = 24, 104, 96
    T.label(fy + fh / 2, "frames")
    for s in [0.0, 0.17, 0.35, 0.5, 0.65, 0.82, 1.0]:
        cx = float(T.x(s))
        sx.rect(cx - fw / 2, fy, fw, fh, radius=5, fill=WHITE, stroke=FAINT, width=0.9)
        draw_frame(frames[round(min(SHARES, key=lambda v: abs(v - s)), 4)], cx - fw / 2 + 14, fy + 54, 2.2)
    # b: the three phases
    sx.text("b", 18, 160, 16, INK, weight="bold")
    T.label(160, "phase")
    for (s0, s1, col, tag) in [(0, 0.35, ORANGE, "strike"), (0.35, 0.65, PLUM, "go"), (0.6, 1.0, BLUE, "close")]:
        y = 150 if tag != "close" else 168
        sx.rect(float(T.x(s0)), y, float(T.x(s1) - T.x(s0)), 12, radius=4, fill=col, stroke=None, opacity=70)
        ty = y - 4 if tag != "close" else y + 26
        sx.text(tag, float(T.x(s0)) + 6, ty, 10, col, weight="bold")
    # c: values on the same axis
    sx.text("c", 18, 220, 16, INK, weight="bold")
    py, ph = 222, 150
    T.label(py + ph / 2, "values")
    Y = lambda v: py + ph - v * ph
    sx.line(T.x0, Y(0), T.x1, Y(0), stroke=FAINT, width=1)
    sx.line(T.x0, Y(1), T.x1, Y(1), stroke=FAINT, width=1, dash=[3, 3])
    smooth = lambda u: (lambda v: v * v * (3 - 2 * v))(min(max(u, 0), 1))
    draw = [(s, smooth(s / 0.35)) for s in SHARES]
    gone = [(s, 1 - smooth((s - 0.35) / 0.3)) for s in SHARES]
    sx.poly([(float(T.x(s)), Y(v)) for s, v in draw], stroke=ORANGE, width=2.4)
    sx.poly([(float(T.x(s)), Y(v)) for s, v in gone], stroke=PLUM, width=2.4)
    # where the x travels, as a share of its way
    xs = []
    for s in SHARES:
        rs = [r for r in frames[round(s, 4)] if r.get("pair") in stays and r["opacity"] > 0.5]
        if rs:
            b = bbox(rs[0]["d"])
            xs.append((s, b[0]))
    if xs:
        a0, a1 = xs[0][1], xs[-1][1]
        sx.poly([(float(T.x(s)), Y((v - a0) / (a1 - a0) if abs(a1 - a0) > 1e-9 else 0)) for s, v in xs], stroke=BLUE,
                width=2.4)
        sx.text("x", float(T.x(0.9)), Y(0.85) - 6, 11, BLUE, weight="bold")
    sx.text("drawn", float(T.x(0.06)), Y(0.55), 10, ORANGE, weight="bold")
    sx.text("opacity", float(T.x(0.52)) + 6, Y(0.45), 10, PLUM, weight="bold")
    T.axis(400, [0, 0.25, 0.5, 0.75, 1])
