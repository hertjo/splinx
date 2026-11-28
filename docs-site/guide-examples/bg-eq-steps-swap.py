import re

from splinx import draw as sx
from splinx.tex import xform

# Figure style v2: rows that share one time axis (the share of one step), frames of the object itself, short
# labels only; the maths is in the caption.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
BLUE, ORANGE, GREEN, PLUM, TEAL = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8", "#0C8599"
WHITE = "#FFFFFF"
NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")
COL = {"term": BLUE, "sign": ORANGE, "order": GREEN, "symbol": TEAL, "fold": PLUM, "copy": PLUM, "hint": PLUM, "tag": PLUM}


def bbox(d):
    v = [float(n) for n in NUM.findall(d)]
    return min(v[0::2]), min(v[1::2]), max(v[0::2]), max(v[1::2])


def draw(runs, x, y, k, faded=(), pick=None):
    """The runs with their baseline at (x, y), k times typeset size; their boxes by pair."""
    boxes = {}
    for r in runs:
        p = r.get("pair")
        col = FAINT if p in faded else (pick.get(p, INK) if pick else INK)
        sx.session().queue("path.create", d=xform(r["d"], k, 0, 0, k, x, y), closed=True,
                           appearance={"fill": col, "stroke": None, "opacity": 100 * r["opacity"]})
        b = bbox(r["d"])
        boxes[p] = (x + k * b[0], y + k * b[1], x + k * b[2], y + k * b[3])
    return boxes


A, B = r"\pi^{s-1/2}", r"\pi^{-(1-s)/2}"
SHARES = [i / 40 for i in range(41)]
W, H = 1180, 520
with sx.doc("bg-eq-steps-swap", W, H):
    m = sx.session().ex("equation.match", a=A, b=B, frames=SHARES)
    frames = {round(f["at"], 3): f["runs"] for f in m["frames"]}
    pairs = m["pairs"]
    minus = next(i for i, p in enumerate(pairs) if p["aText"] == "-")
    ess = next(i for i, p in enumerate(pairs) if p["aText"] == "s")
    pick = {minus: ORANGE, ess: BLUE}

    # a: which glyph becomes which (fading glyphs pale)
    sx.text("a", 18, 34, 16, INK, weight="bold")
    gone = {i for i, p in enumerate(pairs) if p["motion"] in ("fadeOut", "cancel")}
    new = {i for i, p in enumerate(pairs) if p["motion"] == "fadeIn"}
    k = 5.2
    top = draw(frames[0.0], 60, 190, k, gone, pick)
    bot = draw(frames[1.0], 60, 340, k, new, pick)
    for i, p in enumerate(pairs):
        if i not in top or i not in bot or p["motion"] in ("fadeOut", "fadeIn", "cancel"):
            continue
        (a0, _, a2, a3), (b0, b1, b2, _) = top[i], bot[i]
        col = pick.get(i, COL.get(p["reason"], DIM))
        p0, p1 = ((a0 + a2) / 2, a3 + 5), ((b0 + b2) / 2, b1 - 5)
        sx.line(p0[0], p0[1], p1[0], p1[1], stroke=col, width=1.8 if i in pick else 1.1)
        sx.circle(p0[0], p0[1], 2.6, fill=col, stroke=WHITE, width=1)
        sx.circle(p1[0], p1[1], 2.6, fill=col, stroke=WHITE, width=1)

    # b: frames on a time axis, and the height of the minus and the s above their line on the same axis
    X0, X1 = 480, 1100
    xt = lambda s: X0 + s * (X1 - X0)
    sx.text("b", 400, 34, 16, INK, weight="bold")
    for s in (0.0, 0.25, 0.5, 0.75, 1.0):
        cx = xt(s)
        sx.rect(cx - 62, 36, 124, 92, radius=5, fill=WHITE, stroke=FAINT, width=0.9)
        draw(frames[round(s, 3)], cx - 50, 102, 2.6, pick=pick)

    def centre(runs, pair):
        bs = [bbox(r["d"]) for r in runs if r.get("pair") == pair and r["opacity"] > 0.5]
        if not bs:
            return None
        b = bs[0]
        return (b[0] + b[2]) / 2, (b[1] + b[3]) / 2

    sx.text("c", 400, 196, 16, INK, weight="bold")
    py, ph = 180, 180
    rows = {}
    for pair in (minus, ess):
        base = centre(frames[0.0], pair)[1]
        rows[pair] = [(s, base - c[1]) for s in SHARES if (c := centre(frames[round(s, 3)], pair))]
    hi = max(h for r in rows.values() for _, h in r) * 1.15 or 1
    Y = lambda v: py + ph - v / hi * ph
    sx.line(X0, Y(0), X1, Y(0), stroke=FAINT, width=1)
    for pair, col in ((ess, BLUE), (minus, ORANGE)):
        sx.poly([(xt(s), Y(h)) for s, h in rows[pair]], stroke=col, width=2.4)
        for s, h in rows[pair][::8]:
            sx.circle(xt(s), Y(h), 3.8, fill=col, stroke=WHITE, width=1.4)
    peak = max(rows[ess], key=lambda q: q[1])
    sx.text("s", xt(peak[0]) + 8, Y(peak[1]) - 6, 13, BLUE, weight="bold")
    sx.text("−", xt(0.62), Y(max(h for _, h in rows[minus])) - 8, 13, ORANGE, weight="bold")
    sx.text("HEIGHT", X0 - 14, py + ph / 2 + 4, 9.5, DIM, anchor="right", weight="bold", tracking=1.1)

    # d: how far each moves across, on the same axis
    sx.text("d", 400, 404, 16, INK, weight="bold")
    qy, qh = 396, 70
    for pair, col in ((ess, BLUE), (minus, ORANGE)):
        c0, c1 = centre(frames[0.0], pair)[0], centre(frames[1.0], pair)[0]
        span = c1 - c0 if abs(c1 - c0) > 1e-9 else 1
        sx.poly([(xt(s), qy + qh - (c[0] - c0) / span * qh) for s in SHARES if (c := centre(frames[round(s, 3)], pair))],
                stroke=col, width=2.4)
    sx.line(X0, qy + qh, X1, qy + qh, stroke=FAINT, width=1)
    sx.line(X0, qy, X1, qy, stroke=FAINT, width=1, dash=[3, 3])
    sx.text("ACROSS", X0 - 14, qy + qh / 2 + 4, 9.5, DIM, anchor="right", weight="bold", tracking=1.1)
    for s in (0, 0.25, 0.5, 0.75, 1):
        sx.line(xt(s), 486, xt(s), 490, stroke=FAINT, width=1)
        sx.text("%g" % s, xt(s), 504, 10, DIM, anchor="center")
