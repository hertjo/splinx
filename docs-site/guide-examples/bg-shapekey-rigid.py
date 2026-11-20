import math

from splinx import draw as sx
from splinx.anim.morphs import parse_path, path_d
from splinx.client import Session

# An arrow keyed at two times, the second turned 150° about its centre, matched anchor to anchor (first vertices).
# The engine's in-betweens (anim.morph) at a third and two thirds of the way, the tip's path dashed: (a) linear, every anchor on a straight line, so the arrow
# shrinks through its centre; (b) rigid (bend 100), the best-fit rotation interpolated, so it turns at full length.
# (c) The arrow's length, tail to tip, over the morph for bend 0, 50 and 100.
INK, DIM, BLUE, ORANGE, GREY = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#B5B3C6"
ARROW = [(-34, -6), (34, -6), (34, -15), (62, 0), (34, 15), (34, 6), (-34, 6)]
TURN = math.radians(150)


def d_of(pts):
    return "M" + " L".join(f"{x:.3f} {y:.3f}" for x, y in pts) + " Z"


def turned(pts, a):
    c, s = math.cos(a), math.sin(a)
    return [(c * x - s * y, s * x + c * y) for x, y in pts]


def moved(d, dx, dy):
    return path_d([(seg + [dx, dy], closed) for seg, closed in parse_path(d)])


def anchors(d):
    return [tuple(seg[:, 0][i]) for seg, _ in parse_path(d) for i in range(len(seg))]


US = [k / 3 for k in range(4)]
GRID = [k / 40 for k in range(41)]
s = Session()
try:
    s.ex("file.new", width=100, height=100)
    a, b = d_of(ARROW), d_of(turned(ARROW, -TURN))
    common = {"from": a, "to": b, "firstVertex": True, "spacing": 0}
    lin = s.ex("anim.morph", **common, at=US, linear=True)["shapes"]
    rig = s.ex("anim.morph", **common, at=US, bend=100)["shapes"]
    lengths, tips = {}, {}
    for bend in (0, 50, 100):
        shapes = s.ex("anim.morph", **common, at=GRID, bend=bend)["shapes"]
        pts = [anchors(d) for d in shapes]
        tips[bend] = [p[3] for p in pts]
        lengths[bend] = [math.dist(((p[0][0] + p[6][0]) / 2, (p[0][1] + p[6][1]) / 2), p[3]) / 96 for p in pts]
finally:
    s.close()

with sx.doc("bg-shapekey-rigid", 700, 290):
    ses = sx.session()
    for col, (tag, shapes) in enumerate((("(a)", lin), ("(b)", rig))):
        x0, cx, cy = 230 * col, 115 + 230 * col, 140
        sx.text(tag, x0 + 20, 24, 13, INK)
        for k, d in enumerate(shapes):
            end = k in (0, len(shapes) - 1)
            ses.queue("path.create", d=moved(d, cx, cy), appearance={"fill": None, "stroke": (BLUE if k == 0 else ORANGE) if end else GREY, "width": 1.6 if end else 0.9})
        sx.poly([(x + cx, y + cy) for x, y in tips[0 if col == 0 else 100]], stroke=INK, width=1, dash=[3, 3])
        sx.circle(cx, cy, 2.2, fill=INK, stroke=None)
        sx.text("linear" if col == 0 else "rigid, bend 100", cx, 270, 11, DIM, anchor="center")
    # (c) length over the morph
    sx.text("(c)", 480, 24, 13, INK)
    X0, X1, Y0, Y1 = 510, 680, 220, 60
    X = lambda u: X0 + (X1 - X0) * u  # noqa: E731
    Y = lambda v: Y0 + (Y1 - Y0) * v  # noqa: E731
    sx.line(X0, Y0, X1, Y0, stroke=DIM, width=0.8)
    sx.line(X0, Y0, X0, Y1 - 6, stroke=DIM, width=0.8)
    sx.line(X0, Y(1), X1, Y(1), stroke=GREY, width=0.6, dash=[3, 3])
    for v, lab in ((0, "0"), (0.5, "½"), (1, "1")):
        sx.text(lab, X0 - 8, Y(v) + 4, 10, DIM, anchor="right")
    for u, lab in ((0, "0"), (0.5, "½"), (1, "1")):
        sx.text(lab, X(u), Y0 + 16, 10, DIM, anchor="center")
    sx.text("share of the way", (X0 + X1) / 2, Y0 + 34, 10, DIM, anchor="center")
    sx.text("length", X0 - 30, Y1 - 12, 10, DIM)
    for bend, col in ((0, GREY), (50, BLUE), (100, ORANGE)):
        sx.poly([(X(u), Y(v)) for u, v in zip(GRID, lengths[bend])], stroke=col, width=1.8)
        u = 0.5
        v = lengths[bend][20]
        sx.text(f"bend {bend}", X(u), Y(v) + (-8 if bend == 100 else 18), 10, col if bend else DIM, anchor="center")
