import re

from splinx import draw as sx
from splinx.tex import xform

# Figure style v2: the object itself, short labels only; the maths is in the caption.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
BLUE, ORANGE, GREEN, PLUM, TEAL = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8", "#0C8599"
WHITE = "#FFFFFF"
NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")
# what each reason is drawn in
COL = {"term": BLUE, "sign": ORANGE, "order": GREEN, "symbol": TEAL, "fold": PLUM, "copy": PLUM, "hint": PLUM, "tag": PLUM}


def bbox(d):
    v = [float(n) for n in NUM.findall(d)]
    return min(v[0::2]), min(v[1::2]), max(v[0::2]), max(v[1::2])


def draw(runs, x, y, k, fade_pairs=(), faded=FAINT):
    """The runs placed with their baseline at (x, y), k times typeset size; their boxes by pair."""
    boxes = {}
    for r in runs:
        col = faded if r.get("pair") in fade_pairs else INK
        sx.session().queue("path.create", d=xform(r["d"], k, 0, 0, k, x, y), closed=True,
                           appearance={"fill": col, "stroke": None})
        b = bbox(r["d"])
        boxes[r.get("pair")] = (x + k * b[0], y + k * b[1], x + k * b[2], y + k * b[3])
    return boxes


def panel(tag, a, b, x, y, k=3.4, **kw):
    m = sx.session().ex("equation.match", a=a, b=b, frames=[0.0, 1.0], **kw)
    pairs = m["pairs"]
    gone = {i for i, p in enumerate(pairs) if p["motion"] in ("fadeOut", "cancel")}
    new = {i for i, p in enumerate(pairs) if p["motion"] == "fadeIn"}
    sx.text(tag, x - 30, y - 60, 16, INK, weight="bold")
    top = draw(m["frames"][0]["runs"], x, y - 40, k, gone)
    bot = draw(m["frames"][1]["runs"], x, y + 70, k, new)
    for i, p in enumerate(pairs):
        if i not in top or i not in bot or p["motion"] in ("fadeOut", "fadeIn", "cancel"):
            continue
        (a0, _, a2, a3), (b0, b1, b2, _) = top[i], bot[i]
        col = COL.get(p["reason"], DIM)
        p0, p1 = ((a0 + a2) / 2, a3 + 4), ((b0 + b2) / 2, b1 - 4)
        sx.poly([p0, ((p0[0] + p1[0]) / 2, (p0[1] + p1[1]) / 2 + (6 if p["transposed"] else 0)), p1], stroke=col,
                width=1.8 if p["transposed"] else 1.2)
        sx.circle(p0[0], p0[1], 2.4, fill=col, stroke=WHITE, width=1)
        sx.circle(p1[0], p1[1], 2.4, fill=col, stroke=WHITE, width=1)


W, H = 1180, 270
with sx.doc("bg-eq-steps-match", W, H):
    panel("a", "2x + 3 = 7", "2x = 7 - 3", 80, 120)
    panel("b", r"\morphid{x}{x}^{\morphid{s}{2}} \morphid{p}{+} 6x + 9 = 7 + 9", r"(\morphid{x}{x} \morphid{p}{+} 3)^{\morphid{s}{2}} = 16", 560, 120)
    # legend: one or two words each
    lx = 80
    for tag, col in [("term", BLUE), ("sign", ORANGE), ("order", GREEN), ("tag, hint", PLUM),
                     ("fades", FAINT)]:
        sx.circle(lx, 246, 4, fill=col, stroke=WHITE, width=1)
        sx.text(tag, lx + 9, 250, 10.5, DIM)
        lx += 90 + 6 * len(tag)
