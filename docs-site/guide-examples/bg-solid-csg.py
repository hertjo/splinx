import numpy as np
from splinx import draw as sx

# A boolean in cross-section: a box A and a ball B. Every face of each is cut where the other's surface crosses it and
# each piece is classed as inside or outside the other solid, which is what clipping by the other's BSP tree does. A
# union keeps both outsides, a difference A's outside and B's inside (turned to face the hole), an intersection both
# insides. Kept pieces are solid, with the result shaded; the pieces thrown away are dotted.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def square(c, r):
    return np.array([(c[0] - r, c[1] - r), (c[0] + r, c[1] - r), (c[0] + r, c[1] + r), (c[0] - r, c[1] + r)], float)

def ball(c, r, n=48):
    a = 2 * np.pi * np.arange(n) / n
    return np.stack([c[0] + r * np.cos(a), c[1] + r * np.sin(a)], 1)

def inside(p, poly):
    c = False
    for k in range(len(poly)):
        a, b = poly[k], poly[(k + 1) % len(poly)]
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]):
            c = not c
    return c

def pieces(poly, other):
    """The edges of `poly`, cut where `other`'s outline crosses them, each as (a, b, inside other)."""
    out = []
    for k in range(len(poly)):
        a, b = poly[k], poly[(k + 1) % len(poly)]
        ts = [0.0, 1.0]
        for j in range(len(other)):
            p, q = other[j], other[(j + 1) % len(other)]
            d, e = b - a, q - p
            den = d[0] * e[1] - d[1] * e[0]
            if abs(den) < 1e-12:
                continue
            w = p - a
            t = (w[0] * e[1] - w[1] * e[0]) / den
            u = (w[0] * d[1] - w[1] * d[0]) / den
            if 0 < t < 1 and 0 <= u <= 1:
                ts.append(t)
        ts.sort()
        for t0, t1 in zip(ts, ts[1:]):
            p0, p1 = a + t0 * (b - a), a + t1 * (b - a)
            out.append((p0, p1, inside((p0 + p1) / 2, other)))
    return out

ops = [("union", (False, False)), ("difference", (False, True)), ("intersection", (True, True))]
with sx.doc("bg-solid-csg", 640, 226):
    for k, (name, (keep_a, keep_b)) in enumerate(ops):
        cx = 108 + 212 * k
        A, B = square((cx - 14, 96), 54), ball((cx + 40, 96), 46)
        x0, y0, n = cx - 70, 40, 160
        g = np.arange(n) + 0.5
        inA = (np.abs(g[None, :] + x0 - (cx - 14)) < 54) & (np.abs(g[:, None] + y0 - 96) < 54)
        inB = (g[None, :] + x0 - (cx + 40)) ** 2 + (g[:, None] + y0 - 96) ** 2 < (46 * np.cos(np.pi / 48)) ** 2
        fill = [inA | inB, inA & ~inB, inA & inB][k]
        img = np.zeros((n, n, 4), np.uint8)
        img[..., :3] = (238, 241, 251)
        img[..., 3] = fill * 255
        sx.image(img, x0, y0, n, n, name=f"fill{k}")
        for poly, other, keep, col in ((A, B, keep_a, BLUE), (B, A, keep_b, ORANGE)):
            for p0, p1, ins in pieces(poly, other):
                kept = ins == keep
                sx.line(p0[0], p0[1], p1[0], p1[1], stroke=col if kept else "#B9BDCC", width=2.2 if kept else 1.0,
                        dash=None if kept else [1.5, 2.5])
        sx.text(name, cx + 10, 188, 13, INK, anchor="center")
    sx.text("A", 30, 34, 13, BLUE)
    sx.text("B", 172, 34, 13, ORANGE)
