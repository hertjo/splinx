import numpy as np
from splinx import draw as sx
from splinx.geo.booleans import _engine

# The engine's Symbol Sprayer along one straight drag (dashed) at three densities. Each sample of the drag is
# jittered by up to half the brush radius and kept only if it lands at least the minimum gap from the instance
# before it; the counts are the engine's.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
drag = [[30 + 3 * i, 0.0] for i in range(160)]

s = _engine()
r = s.ex("file.new", width=640, height=300)
rows = []
try:
    pid = s.ex("path.create", d="M-5,0 C-5,2.76 -2.76,5 0,5 C2.76,5 5,2.76 5,0 C5,-2.76 2.76,-5 0,-5 C-2.76,-5 -5,-2.76 -5,0 Z",
               closed=True)["id"]
    s.ex("select.set", ids=[pid])
    s.ex("symbol.new", name="cell")
    for dens in (1, 5, 10):
        s.ex("select.set", ids=[])
        res = s.ex("symbol.spray", name="cell", points=drag, density=dens, radius=12)
        kids = s.ex("document.node", id=res["id"])["kind"]["children"]
        rows.append((dens, [k["kind"]["xf"] for k in kids]))
finally:
    s.ex("file.close", index=r["index"])

with sx.doc("bg-symbol-spray", 640, 230):
    for j, (dens, xfs) in enumerate(rows):
        y = 40 + 72 * j
        sx.line(30, y, 30 + 3 * 159, y, stroke="#C9CCDA", width=0.8, dash=[3, 3])
        for a, b, c, d, e, f in xfs:
            rad = 10 * a
            ang = np.linspace(0, 2 * np.pi, 20)
            sx.poly(np.c_[e + rad * np.cos(ang), y + f + rad * np.sin(ang)], closed=True, fill="#C8D2F5", stroke=BLUE, width=0.8)
        sx.text(f"density {dens}", 540, y - 2, 13, INK, anchor="left")
        sx.text(f"{len(xfs)} instances", 540, y + 16, 13, DIM, anchor="left")
