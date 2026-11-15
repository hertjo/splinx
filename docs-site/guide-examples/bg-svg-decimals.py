import base64
import re
import numpy as np
from splinx import draw as sx
from splinx.client import Session

# A plot-like figure (a 600-point line and 150 dots) exported as SVG by the engine at each Decimal setting from 1 to
# 7, with and without Minify; the bars are the files' real sizes. Right: two neighbouring points of the line magnified
# 330 times, on a grid of 0.1 pt: the exact points (blue) and the points the export writes with one decimal (orange).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
x = np.linspace(10, 310, 600)
y = 100 + 60 * np.sin(x / 23) + 8 * np.sin(x / 3.1)
rng = np.random.default_rng(1)
dots = rng.uniform((20, 20), (300, 180), (150, 2))


def disc(cx, cy, r=2.0):
    k = 0.5523 * r
    return (f"M{cx + r:.17g},{cy:.17g} C{cx + r:.17g},{cy + k:.17g} {cx + k:.17g},{cy + r:.17g} {cx:.17g},{cy + r:.17g} "
            f"C{cx - k:.17g},{cy + r:.17g} {cx - r:.17g},{cy + k:.17g} {cx - r:.17g},{cy:.17g} C{cx - r:.17g},{cy - k:.17g} {cx - k:.17g},{cy - r:.17g} "
            f"{cx:.17g},{cy - r:.17g} C{cx + k:.17g},{cy - r:.17g} {cx + r:.17g},{cy - k:.17g} {cx + r:.17g},{cy:.17g} Z")


s = Session()
s.sources = False
r = s.ex("file.new", width=320, height=200)
try:
    s.ex("path.create", d="M" + " L".join(f"{a:.17g},{b:.17g}" for a, b in zip(x, y)), appearance={"stroke": BLUE, "width": 1})
    for cx, cy in dots:
        s.ex("path.create", d=disc(cx, cy), closed=True, appearance={"fill": ORANGE})
    sizes = {d: [s.ex("document.export", format="svg", decimals=d, minify=m)["bytes"] for m in (False, True)]
             for d in range(1, 8)}
    svg1 = base64.b64decode(s.ex("document.export", format="svg", decimals=1)["dataBase64"]).decode()
finally:
    s.ex("file.close", index=r["index"])
    s.close()
line = re.search(r'<path d="(M[^"]*)"', svg1).group(1)
P1 = np.array([[float(v) for v in t.split()] for t in re.split(r"\s*[ML]", line) if t.strip()])

with sx.doc("bg-svg-decimals", 640, 270):
    # bars
    bx, by, bw, bh = 60, 220, 280, 180
    top = 70000
    for k in (20000, 40000, 60000):
        yy = by - bh * k / top
        sx.line(bx, yy, bx + bw, yy, stroke="#E3E5EE", width=0.7)
        sx.text(f"{k // 1000} kB", bx - 8, yy + 5, 14, DIM, anchor="right")
    for d, (full, mini) in sizes.items():
        xx = bx + (d - 0.5) * bw / 7
        sx.rect(xx - 14, by - bh * full / top, 28, bh * full / top, fill="#EEF1FB", stroke=BLUE, width=1.0)
        sx.text(str(d), xx, by + 20, 14, INK, anchor="center")
    sx.line(bx, by, bx + bw, by, stroke=DIM, width=0.8)
    sx.text("decimal places", bx + bw / 2, by + 42, 14, DIM, anchor="center")
    saved = np.mean([f - m for f, m in sizes.values()])
    sx.text(f"Minify: about {saved / 1000:.1f} kB less", bx + 4, by - bh - 8, 14, INK)
    # magnified stretch: two neighbouring samples where the line is nearly level, 330 times
    i0 = min(range(100, 500), key=lambda i: abs(y[i + 1] - y[i]) + abs((y[i] * 10) % 1 - 0.5))
    x0 = float(np.floor(x[i0] * 10) / 10) - 0.05
    ylo = float(np.floor(min(y[i0], y[i0 + 1]) * 10) / 10) - 0.1
    zx, zy, Z = 410, 40, 330.0
    X = lambda v: zx + (v - x0) * Z
    Y = lambda v: zy + (v - ylo) * Z
    for i in range(8):
        gx = np.ceil(x0 * 10) / 10 + i / 10
        if gx <= x0 + 0.6:
            sx.line(X(gx), Y(ylo), X(gx), Y(ylo + 0.4), stroke="#E3E5EE", width=0.8)
    for j in range(5):
        sx.line(X(x0), Y(ylo + j / 10), X(x0 + 0.6), Y(ylo + j / 10), stroke="#E3E5EE", width=0.8)
    j1 = int(np.argmin(np.abs(P1[:, 0] - x[i0])))
    E, Q = np.array([[x[i0], y[i0]], [x[i0 + 1], y[i0 + 1]]]), P1[j1:j1 + 2]
    sx.poly(np.c_[X(E[:, 0]), Y(E[:, 1])], stroke=BLUE, width=1.4)
    sx.poly(np.c_[X(Q[:, 0]), Y(Q[:, 1])], stroke=ORANGE, width=1.4, dash=[5, 3])
    for (a, b), (c, d) in zip(E, Q):
        sx.circle(X(a), Y(b), 4, fill=BLUE, stroke=None)
        sx.circle(X(c), Y(d), 4, fill=ORANGE, stroke=None)
    sx.text("grid: 0.1 pt", X(x0 + 0.3), Y(ylo + 0.4) + 24, 14, DIM, anchor="center")
    sx.text("exact", X(x0 + 0.3) - 50, Y(ylo + 0.4) + 48, 14, BLUE, anchor="center")
    sx.text("1 decimal", X(x0 + 0.3) + 40, Y(ylo + 0.4) + 48, 14, ORANGE, anchor="center")
