import re

import numpy as np

from splinx import draw as sx
from splinx.tex import xform

# Figure style v2: rows that share one time axis (here the share of one step), frames of the object itself, short
# labels only; the maths is in the caption.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
BLUE, ORANGE, GREEN, PLUM, TEAL = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8", "#0C8599"
WHITE = "#FFFFFF"
NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")


class TimeRows:
    """Rows that share one time axis: x(t) maps the share of the step to the page."""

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
    xs, ys = v[0::2], v[1::2]
    return min(xs), min(ys), max(xs), max(ys)


W, H = 1180, 560
with sx.doc("bg-eq-steps-transpose", W, H):
    A, B = "3x + 5 = 20", "3x = 20 - 5"
    SHARES = [i / 40 for i in range(41)]
    m = sx.session().ex("equation.match", a=A, b=B, frames=SHARES)
    frames = {round(f["at"], 3): f["runs"] for f in m["frames"]}
    pairs = m["pairs"]
    # the pairs of the moving term (5 and its sign) and of what stays on the line (= and 20)
    five = next(i for i, p in enumerate(pairs) if p["aText"] == "5")
    sign = next(i for i, p in enumerate(pairs) if p["aText"] == "+")
    eks = next(i for i, p in enumerate(pairs) if p["aText"] == "x")


    def centre(runs, pair):
        bs = [bbox(r["d"]) for r in runs if r.get("pair") == pair and r["opacity"] > 0.5]
        if not bs:
            return None
        b = bs[0]
        return (b[0] + b[2]) / 2, (b[1] + b[3]) / 2


    def draw_frame(runs, x, y, w, h, scale):
        for r in runs:
            col = r.get("color") or INK
            sx.session().queue("path.create", d=xform(r["d"], scale, 0, 0, scale, x, y), closed=True,
                               appearance={"fill": col, "stroke": None, "opacity": 100 * r["opacity"]})


    T = TimeRows(170, 1060, 0, 1)
    # a: frames
    sx.text("a", 18, 32, 16, INK, weight="bold")
    fy = 30
    T.label(fy + 40, "frames")
    shown = [0.0, 0.25, 0.5, 0.75, 1.0]
    fw, fh, sc = 196, 76, 2.4
    for s in shown:
        cx = float(T.x(s))
        sx.rect(cx - fw / 2, fy, fw, fh, radius=5, fill=WHITE, stroke=FAINT, width=0.9)
        draw_frame(frames[round(s, 3)], cx - 78, fy + 56, fw, fh, sc)
    # b: height of the travelling term above its line, and of what stays
    sx.text("b", 18, 160, 16, INK, weight="bold")
    py, ph = 150, 140
    T.label(py + ph / 2, "height")
    base = centre(frames[0.0], five)[1]
    hs = [(s, base - c[1]) for s in SHARES if (c := centre(frames[round(s, 3)], five))]
    top = max(h for _, h in hs) * 1.15
    Y = lambda v: py + ph - v / top * ph
    sx.line(T.x0, Y(0), T.x1, Y(0), stroke=FAINT, width=1)
    sx.poly([(float(T.x(s)), Y(h)) for s, h in hs], stroke=ORANGE, width=2.4)
    for s, h in hs[::5]:
        point(float(T.x(s)), Y(h), ORANGE)
    sx.text("5", float(T.x(0.5)) + 8, Y(max(h for _, h in hs)) - 6, 11, ORANGE, weight="bold")
    # c: sideways travel of each
    sx.text("c", 18, 330, 16, INK, weight="bold")
    qy, qh = 320, 110
    T.label(qy + qh / 2, "across")
    x0 = centre(frames[0.0], five)[0]
    x1 = centre(frames[1.0], five)[0]
    e0 = centre(frames[0.0], eks)[0]
    e1 = centre(frames[1.0], eks)[0]
    sh = lambda c0, c1, c: (c - c0) / (c1 - c0) if abs(c1 - c0) > 1e-9 else 0
    Q = lambda v: qy + qh - v * qh
    sx.line(T.x0, Q(0), T.x1, Q(0), stroke=FAINT, width=1)
    sx.line(T.x0, Q(1), T.x1, Q(1), stroke=FAINT, width=1, dash=[3, 3])
    sx.poly([(float(T.x(s)), Q(sh(x0, x1, c[0]))) for s in SHARES if (c := centre(frames[round(s, 3)], five))],
            stroke=ORANGE, width=2.4)
    sx.poly([(float(T.x(s)), Q(sh(e0, e1, c[0]))) for s in SHARES if (c := centre(frames[round(s, 3)], eks))],
            stroke=BLUE, width=2.4)
    sx.text("5", float(T.x(0.97)), Q(1) - 8, 11, ORANGE, weight="bold")
    sx.text("3x", float(T.x(0.83)), Q(1) - 8, 11, BLUE, weight="bold")
    # d: when the sign turns
    sx.text("d", 18, 470, 16, INK, weight="bold")
    T.label(470, "sign")
    sx.rect(float(T.x(0.35)), 463, float(T.x(0.65) - T.x(0.35)), 14, radius=4, fill=ORANGE, stroke=None, opacity=30)
    for s in (0.2, 0.5, 0.8):
        runs = [r for r in frames[round(s, 3)] if r.get("pair") == sign]
        for r in runs:
            b = bbox(r["d"])
            k = 2.2
            w, h = (b[2] - b[0]) * k, (b[3] - b[1]) * k
            draw_frame([dict(r, d=xform(r["d"], 1, 0, 0, 1, -b[0], -b[1]))], float(T.x(s)) - w / 2, 470 - h / 2, 0, 0, k)
    T.axis(520, [0, 0.25, 0.5, 0.75, 1])
