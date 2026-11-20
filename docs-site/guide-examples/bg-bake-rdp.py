import math

from splinx import draw as sx
from splinx.client import Session

# (a) A wiggle on a dot's x, sampled by the engine at 30 frames a second (grey dots), baked at a tolerance of 2 pt
# (drawn wide enough to see): the kept samples (orange) joined by straight lines (blue); the band is ±2 pt about the
# keys. (b) How many keys a bake keeps against the tolerance, for the same wiggle and for a sine of the same size,
# from the engine's anim.bake at each tolerance; 0.25 pt is the default.
INK, DIM, BLUE, ORANGE, GREY, BAND = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#B5B3C6", "#E6E9F8"
DUR, FPS = 4.0, 30
TOLS = [0.05, 0.1, 0.25, 0.5, 1, 2, 4, 8]
s = Session()
try:
    s.ex("file.new", width=200, height=200)
    dot = s.ex("shape.ellipse", x=90, y=90, width=20, height=20)["id"]
    s.ex("anim.settings", duration=DUR, fps=FPS)
    counts = {}
    for name, expr in (("wiggle", "wiggle(1.2, 30)"), ("sine", "30 * sin(tau * 0.6 * t)")):
        s.ex("anim.setExpression", ids=[dot], prop="x", expr=expr)
        if name == "wiggle":
            samples = [(k / FPS, s.ex("anim.valueAt", id=dot, prop="x", t=k / FPS)) for k in range(int(DUR * FPS) + 1)]
            s.ex("anim.bake", ids=[dot], prop="x", tolerance=2)
            kept = [(k["t"], k["value"]) for k in s.ex("anim.list", ids=[dot])["tracks"][0]["keys"]]
            s.ex("edit.undo")
        counts[name] = []
        for tol in TOLS:
            r = s.ex("anim.bake", ids=[dot], prop="x", tolerance=tol)["tracks"][0]
            counts[name].append(r["keys"])
            s.ex("edit.undo")
finally:
    s.close()

with sx.doc("bg-bake-rdp", 700, 280):
    # (a)
    sx.text("(a)", 20, 24, 13, INK)
    X0, X1, YM, K = 50, 400, 140, 2.6
    X = lambda t: X0 + (X1 - X0) * t / DUR  # noqa: E731
    Y = lambda v: YM - K * v  # noqa: E731
    band = [(X(t), Y(v + 2)) for t, v in kept] + [(X(t), Y(v - 2)) for t, v in reversed(kept)]
    sx.poly(band, closed=True, fill=BAND, stroke=None)
    sx.line(X0, Y(0), X1, Y(0), stroke=GREY, width=0.6, dash=[3, 3])
    for t, v in samples:
        sx.circle(X(t), Y(v), 1.3, fill=GREY, stroke=None)
    sx.poly([(X(t), Y(v)) for t, v in kept], stroke=BLUE, width=1.4)
    for t, v in kept:
        x, y = X(t), Y(v)
        sx.poly([(x, y - 3.5), (x + 3.5, y), (x, y + 3.5), (x - 3.5, y)], closed=True, fill=ORANGE, stroke=None)
    for t in range(int(DUR) + 1):
        sx.text(f"{t} s", X(t), 262, 10, DIM, anchor="center")
    sx.text(f"{len(samples)} samples, {len(kept)} keys", (X0 + X1) / 2, 30, 11, DIM, anchor="center")
    # (b)
    sx.text("(b)", 450, 24, 13, INK)
    BX0, BX1, BY0, BY1 = 490, 640, 230, 60
    lx = lambda tol: BX0 + (BX1 - BX0) * (math.log10(tol) - math.log10(TOLS[0])) / (math.log10(TOLS[-1]) - math.log10(TOLS[0]))  # noqa: E731
    top = max(max(c) for c in counts.values())
    ly = lambda n: BY0 + (BY1 - BY0) * math.log10(n) / math.log10(top * 1.15)  # noqa: E731
    sx.line(BX0, BY0, BX1, BY0, stroke=DIM, width=0.8)
    sx.line(BX0, BY0, BX0, BY1 - 6, stroke=DIM, width=0.8)
    sx.line(lx(0.25), BY0, lx(0.25), BY1, stroke=GREY, width=0.6, dash=[3, 3])
    for tol in (0.1, 1, 8):
        sx.text(f"{tol:g}", lx(tol), BY0 + 16, 10, DIM, anchor="center")
    sx.text("tolerance (pt)", (BX0 + BX1) / 2, BY0 + 34, 10, DIM, anchor="center")
    for n in (2, 10, 50):
        if n <= top * 1.15:
            sx.text(str(n), BX0 - 8, ly(n) + 4, 10, DIM, anchor="right")
    sx.text("keys", BX0 - 30, BY1 - 12, 10, DIM)
    for name, col in (("wiggle", ORANGE), ("sine", BLUE)):
        pts = [(lx(t), ly(n)) for t, n in zip(TOLS, counts[name])]
        sx.poly(pts, stroke=col, width=1.6)
        for x, y in pts:
            sx.circle(x, y, 2.2, fill=col, stroke=None)
        sx.text(name, pts[-1][0] + 8, pts[-1][1] + 4, 10, col)
    sx.text("default", lx(0.25) + 4, BY1 + 4, 9, DIM)
