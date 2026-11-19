import numpy as np
from splinx import draw as sx
from splinx.client import Session

# (a) The four easing curves at full strength against even spacing, with t = e(u) marked for nine steps.
# (b) One blend of two discs with nine steps, expanded by the engine three times: even, Ease In Out at full strength,
# and a colour shift of 50 with even spacing. The discs' centres and colours are read back from the expanded steps.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
CURVES = {
    "Ease In": lambda u: u * u,
    "Ease Out": lambda u: u * (2 - u),
    "Ease In Out": lambda u: u * u * (3 - 2 * u),
    "Ease Out In": lambda u: np.where(u < 0.5, 2 * u * (1 - u), 0.5 + 2 * (u - 0.5) ** 2),
}
N = 9
R = 9


def disc_d(cx, cy, r):
    k = 0.5523 * r
    return (f"M{cx + r},{cy} C{cx + r},{cy + k} {cx + k},{cy + r} {cx},{cy + r} "
            f"C{cx - k},{cy + r} {cx - r},{cy + k} {cx - r},{cy} C{cx - r},{cy - k} {cx - k},{cy - r} {cx},{cy - r} "
            f"C{cx + k},{cy - r} {cx + r},{cy - k} {cx + r},{cy} Z")


def colour(node):
    for it in node["appearance"]["items"]:
        if it["kind"] == "fill":
            c = it["paint"]["color"]
            return "#%02X%02X%02X" % tuple(round(c[k] * 255) for k in "rgb")


def centre(node):
    P = np.array([a["p"] for sp in node["kind"]["path"]["subpaths"] for a in sp["anchors"]])
    return (P.min(0) + P.max(0)) / 2


def expanded(options):
    """The steps of a blend from a blue disc to an orange one, nine steps, with `options` set."""
    s = Session()
    s.sources = False
    r = s.ex("file.new", width=400, height=100)
    try:
        ids = []
        for cx, col in ((20, BLUE), (300, ORANGE)):
            i = s.ex("path.create", d=disc_d(cx, 50, R), closed=True)["id"]
            s.ex("select.set", ids=[i])
            s.ex("paint.setFill", color=col)
            ids.append(i)
        s.ex("select.set", ids=ids)
        b = s.ex("object.blend.make", steps=N)["id"]
        s.ex("select.set", ids=[b])
        if options:
            s.ex("object.blend.options", **options)
        g = s.ex("object.blend.expand")["ids"][0]
        steps = s.ex("document.node", id=g)["kind"]["children"]
        return [(centre(n)[0], colour(n)) for n in steps]
    finally:
        s.ex("file.close", index=r["index"])


rows = [("even", {}), ("Ease In Out", {"ease": "easeInOut", "ramp": 100}), ("colour shift 50", {"colorShift": 50})]
blends = [expanded(o) for _, o in rows]

with sx.doc("bg-blend-easing", 700, 300):
    # (a) a unit square, 200 pt, with the curves
    x0, y0, S = 40, 250, 200
    sx.rect(x0, y0 - S, S, S, fill=None, stroke=DIM, width=0.6)
    sx.line(x0, y0, x0 + S, y0 - S, stroke=DIM, width=0.8, dash=[3, 3])
    u = np.linspace(0, 1, 200)
    uk = np.arange(1, N + 1) / (N + 1)
    cols = [BLUE, ORANGE, INK, "#2B8A3E"]
    for (name, f), col in zip(CURVES.items(), cols):
        sx.poly(np.c_[x0 + S * u, y0 - S * f(u)], stroke=col, width=1.4)
    # the dots of Ease In Out, the curve the middle row of (b) uses
    for a, t in zip(uk, CURVES["Ease In Out"](uk)):
        sx.circle(x0 + S * a, y0 - S * t, 2.6, fill=INK, stroke=None)
    sx.legend([(n, c, "line") for n, c in zip(CURVES, cols)], x0 + S + 14, y0 - S + 8, size=12)
    sx.tex("$u$", x0 + S / 2, y0 + 18, 13, DIM, anchor="center")
    sx.tex("$t = e(u)$", x0 - 8, y0 - S - 10, 13, DIM, anchor="left")
    # (b) the three blends
    bx, top = 360, 80
    for k, ((label, _), steps) in enumerate(zip(rows, blends)):
        y = top + k * 70
        for cx, col in steps:
            sx.circle(bx + cx, y, R, fill=col, stroke=None)
        sx.text(label, bx + 20, y - R - 9, 12, DIM)
