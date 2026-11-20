import math

from splinx import draw as sx

# A three-petalled rose r = cos(3θ) drawn on by Trim Path, the engine's own effect: the same path six times, its end
# at 0, 20, … 100 % of its length. Equal steps of `end` are equal lengths of curve, wherever the curve is fast or slow.
INK, DIM, BLUE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E7E9F4"
R, N = 44, 720
rose = [(R * math.cos(3 * th) * math.cos(th), R * math.cos(3 * th) * math.sin(th)) for th in (math.pi * k / N for k in range(N))]

with sx.doc("bg-trim-drawon", 700, 150):
    s = sx.session()
    for i in range(6):
        cx, cy = 60 + 116 * i, 64
        pts = [(cx + x, cy - y) for x, y in rose]
        sx.poly(pts, closed=True, stroke=PALE, width=1)
        p = sx.poly(pts, closed=True, stroke=BLUE, width=2.6)
        s.ex("effect.apply", effect="path.trim", ids=[p.id], params={"end": 20 * i})
        sx.text(f"end {20 * i} %", cx, 136, 11, DIM, anchor="center")
