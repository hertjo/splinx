import numpy as np

from splinx import draw as sx
from splinx.anim import keys
import splinx.math as sm

# Figure style v2. The Thales template's keys on one time axis: for each object, how much of it is drawn (its
# members' draw, 0 to 1), the statements' line count stepping up, and the highlight's stroke width; the proof
# itself is placed off the page and only its keys are read.
INK, DIM, FAINT, SKY, VIOLET, LILAC, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#6B67EE", "#8C88F0", "#E8590C"
X0, W = 150, 700
ROWS = [("c", VIOLET), ("ab", DIM), ("P", INK), ("pa", SKY), ("op", LILAC), ("tOA", LILAC), ("a1", SKY), ("b1", VIOLET),
        ("right", ORANGE)]

with sx.doc("bg-construct-proof", 900, 470):
    r = sm.proof_template("thales", x=4000, y=0, width=960, height=540, statements=False)
    parts = sx.session().ex("math.construction.list", id=r["id"])["parts"]
    end = r["end"] + 0.5
    X = lambda t: X0 + t / end * W
    top, rh = 20, 34
    for i, (name, col) in enumerate(ROWS):
        y0 = top + i * rh
        mid = parts[name]["shape"]
        ts = np.linspace(0, end, 400)
        v = np.array([keys.value_at(mid, "effect:math.constructionPart:/draw", t) or 0.0 for t in ts])
        pts = [(X(t), y0 + rh - 6 - d * (rh - 12)) for t, d in zip(ts, v)]
        sx.line(X0, y0 + rh - 6, X0 + W, y0 + rh - 6, stroke=FAINT, width=0.5)
        sx.poly(pts + [(X(end), y0 + rh - 6), (X(0), y0 + rh - 6)], closed=True, fill=col, stroke=None, opacity=25)
        sx.poly(pts, stroke=col, width=1.8, fill=None)
        sx.text(name, X0 - 10, y0 + rh / 2 + 2, 12, INK, anchor="right", valign="middle")
    # the highlight: the stroke width of pa
    y0 = top + len(ROWS) * rh + 10
    ts = np.linspace(0, end, 400)
    w = np.array([keys.value_at(parts["pa"]["shape"], "strokeWidth", t) or 2.2 for t in ts])
    lo, hi = 1.5, 6.0
    Y = lambda v: y0 + 50 - (v - lo) / (hi - lo) * 50
    sx.line(X0, Y(2.2), X0 + W, Y(2.2), stroke=FAINT, width=0.5)
    sx.poly(list(zip(X(ts), Y(w))), stroke=SKY, width=1.8, fill=None)
    sx.text("width", X0 - 10, y0 + 30, 12, INK, anchor="right", valign="middle")
    # step starts
    base = y0 + 64
    for k, st in enumerate(r["steps"]):
        x = X(st["t"])
        sx.line(x, top, x, base, stroke=FAINT, width=0.6, dash=[2, 3])
        sx.text(st["kind"] if st["kind"] != "step" else str(k - 2), x, base + 14, 10, DIM, anchor="center")
    sx.line(X0, base, X0 + W, base, stroke=INK, width=0.8)
    for t in range(0, int(end) + 1, 2):
        sx.line(X(t), base, X(t), base + 4, stroke=INK, width=0.8)
        sx.text(f"{t}", X(t), base + 30, 11, DIM, anchor="center")
    sx.text("s", X0 + W + 12, base + 4, 12, INK)
