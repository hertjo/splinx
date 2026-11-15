import numpy as np
from splinx import draw as sx

# A cubic Bézier segment written exactly (four points, as a vector export does) and the same curve sampled as a
# polyline of eight chords. The chords cut inside the curve; their largest gap, computed here, is what a sampled
# export would lose, and it grows with the zoom while the exact segment stays smooth.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
P = np.array([[40, 190], [80, 20], [260, 20], [300, 170]], float)

def B(t):
    t = np.asarray(t, float)[:, None]
    return (1 - t) ** 3 * P[0] + 3 * (1 - t) ** 2 * t * P[1] + 3 * (1 - t) * t ** 2 * P[2] + t ** 3 * P[3]

curve = B(np.linspace(0, 1, 400))
chords = B(np.linspace(0, 1, 9))

def gap(p):
    best = 1e9
    for a, b in zip(chords[:-1], chords[1:]):
        d = b - a
        u = np.clip(np.dot(p - a, d) / np.dot(d, d), 0, 1)
        best = min(best, np.hypot(*(p - a - u * d)))
    return best

g = np.array([gap(p) for p in curve])
worst = curve[g.argmax()]

with sx.doc("bg-export-polyline", 640, 240):
    sx.line(*P[0], *P[1], stroke="#C9CCDA", width=0.8, dash=[3, 2])
    sx.line(*P[3], *P[2], stroke="#C9CCDA", width=0.8, dash=[3, 2])
    for q in P:
        sx.circle(q[0], q[1], 3.2, fill="#FFFFFF", stroke=BLUE, width=1.2)
    sx.poly([tuple(p) for p in curve], fill=None, stroke=BLUE, width=1.6)
    sx.poly([tuple(p) for p in chords], fill=None, stroke=ORANGE, width=1.2)
    for q in chords:
        sx.circle(q[0], q[1], 2.0, fill=ORANGE, stroke=None)  # lint-ok: sample points sit on the curve
    sx.text("exact segment: four points", 330, 70, 13, BLUE)
    sx.text("eight chords: nine sampled points", 330, 96, 13, ORANGE)
    # Enlarged view of the worst gap: a window of 24 by 14 pt around it, eight times larger.
    k, c = 6.0, worst
    bx, by, bw, bh = 470.0, 116.0, 150.0, 84.0
    cx, cy = bx + bw / 2, by + bh / 2
    def inside(p):
        return abs(p[0] - c[0]) * k < bw / 2 - 2 and abs(p[1] - c[1]) * k < bh / 2 - 2
    def view(pts):
        return [(cx + k * (p[0] - c[0]), cy + k * (p[1] - c[1])) for p in pts if inside(p)]
    dense = np.concatenate([np.linspace(a, b, 200) for a, b in zip(chords[:-1], chords[1:])])
    sx.rect(bx, by, bw, bh, fill=None, stroke=DIM, width=0.8)
    sx.poly(view(curve), fill=None, stroke=BLUE, width=1.6)
    sx.poly(view(dense), fill=None, stroke=ORANGE, width=1.2)
    sx.rect(c[0] - bw / 2 / k, c[1] - bh / 2 / k, bw / k, bh / k, fill=None, stroke=DIM, width=0.8)
    sx.text(f"largest gap {g.max():.1f} pt, six times larger", bx + bw / 2 - 20, by + bh + 22, 13, DIM, anchor="center")
