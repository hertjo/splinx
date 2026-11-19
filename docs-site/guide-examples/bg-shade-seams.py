import numpy as np
from splinx import draw as sx

# Four faces of a smooth-shaded ball near its highlight, drawn two ways: one linear gradient per face, fitted by
# least squares to its four corners (left, how exports draw them), and the corners' colours interpolated across
# each face's triangles, channel by channel (right, what the renderer draws). Below each, the brightness down the
# dashed line: the fitted faces step at their shared edge (a faint grid of the faces, which crawls as the ball
# turns); the interpolated ones meet exactly.
BASE = np.array([0.34, 0.47, 0.62])


def shade(p):
    """The colour the vector shading gives a point of the patch: four faces of a 24-segment ball near its
    highlight, lit by a key light (diffuse plus a highlight, as on the Materials page)."""
    x, y = p
    lon, lat = np.radians(-15 + 30 * (x - 40) / 156), np.radians(12 - 24 * (y - 40) / 132)
    n = np.array([np.cos(lat) * np.sin(lon), np.sin(lat), np.cos(lat) * np.cos(lon)])
    light = np.array([-0.35, 0.45, 0.82]) / np.linalg.norm([-0.35, 0.45, 0.82])
    half = (light + np.array([0, 0, 1.0])) / np.linalg.norm(light + np.array([0, 0, 1.0]))
    v = 0.5 + 0.5 * max(np.dot(n, light), 0)
    return np.clip(BASE * v + 0.6 * max(np.dot(n, half), 0) ** 60, 0, 1)


def fit(pts, cols):
    """The face's linear gradient, as the renderer fits it: least squares per channel, then the direction in which
    brightness changes most, with the colours at the two ends (a port of DrawnFace::gradient)."""
    P = np.asarray(pts, float)
    C = np.asarray(cols, float)
    m = P.mean(0)
    X = P - m
    A = X.T @ X
    G = np.linalg.solve(A, X.T @ (C - C.mean(0)))          # 2 × 3: per channel, the change per pt in x and y
    d = G @ np.array([0.3, 0.59, 0.11])
    d = d / np.linalg.norm(d)
    t = X @ d
    at = lambda s: np.clip(C.mean(0) + (G.T @ d) * s, 0, 1)  # noqa: E731
    return m + d * t.min(), m + d * t.max(), at(t.min()), at(t.max())


def hexc(c):
    return "#" + "".join(f"{int(round(255 * v)):02X}" for v in c)


# a 2 × 2 patch of faces, slightly sheared as a ball's faces are
corners = {(i, j): (40 + 70 * i + 8 * j, 40 + 66 * j + 5 * i) for i in range(3) for j in range(3)}
FACES = [[corners[(i, j)], corners[(i + 1, j)], corners[(i + 1, j + 1)], corners[(i, j + 1)]] for i in range(2) for j in range(2)]
LINE_X = 96


def bary(tri, cols, p):
    """The colour at p interpolated across a triangle from its corners (exact per channel), or None outside."""
    (ax, ay), (bx, by), (cx, cy) = tri
    det = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
    u = ((p[0] - ax) * (cy - ay) - (p[1] - ay) * (cx - ax)) / det
    v = ((bx - ax) * (p[1] - ay) - (by - ay) * (p[0] - ax)) / det
    if min(u, v, 1 - u - v) < -1e-9:
        return None
    return (1 - u - v) * cols[0] + u * cols[1] + v * cols[2]


def colour(p, exact):
    for f in FACES:
        if exact:
            for tri in ([f[0], f[1], f[2]], [f[0], f[2], f[3]]):
                c = bary(tri, [shade(q) for q in tri], p)
                if c is not None:
                    return c
        elif inside(f, p):
            a, b, ca, cb = fit(f, [shade(q) for q in f])
            d = b - a
            s_ = np.clip(np.dot(p - a, d) / np.dot(d, d), 0, 1)
            return ca + (cb - ca) * s_
    return None


def panel(x0, exact):
    if exact:   # the field itself, pixel by pixel (what the renderer draws for a smooth face)
        X0, Y0, X1, Y1 = 40, 40, 196, 178
        k = 3
        img = np.zeros(((Y1 - Y0) * k, (X1 - X0) * k, 4), np.uint8)
        for j in range(img.shape[0]):
            for i in range(img.shape[1]):
                c = colour(np.array([X0 + (i + 0.5) / k, Y0 + (j + 0.5) / k]), True)
                if c is not None:
                    img[j, i] = [*(np.round(255 * c)).astype(int), 255]
        sx.image(img, x0 + X0, Y0, X1 - X0, Y1 - Y0, name="exact", smooth=True)
    else:       # one fitted linear gradient per face
        for f in FACES:
            a, b, ca, cb = fit(f, [shade(q) for q in f])
            g = sx.gradient([(0, hexc(ca)), (1, hexc(cb))], start=(x0 + a[0], a[1]), end=(x0 + b[0], b[1]))
            sx.poly([(x0 + q[0], q[1]) for q in f], closed=True, fill=g, stroke=g, width=0.3)
    sx.line(x0 + LINE_X, 44, x0 + LINE_X + 9, 172, stroke="#FFFFFF", width=1, dash=[3, 3])
    us = np.linspace(0, 1, 300)
    xs = 44 + 128 * us                   # (plotted against the distance down the line)
    vals = []
    for u in us:
        c = colour(np.array([LINE_X + 9 * u, 44 + 128 * u]), exact)
        vals.append(np.nan if c is None else float(np.dot(c, [0.3, 0.59, 0.11])))
    vals = np.array(vals)
    y0, h = 220, 70
    lo, hi = np.nanmin(vals) - 0.02, np.nanmax(vals) + 0.02
    sx.rect(x0 + 40, y0, 150, h, fill="#FBF8F3", stroke="#E4DACB", width=0.8)
    pts = [(x0 + x, y0 + h - h * (v - lo) / (hi - lo)) for x, v in zip(xs, vals) if np.isfinite(v)]
    sx.polyline(pts, stroke="#1E1B18", width=1.3)
    u_edge = (106 + 5 * (LINE_X - 40) / 70 - 44) / 128          # where the line crosses the faces' shared edge
    ex = 44 + 128 * u_edge
    sx.line(x0 + ex, y0, x0 + ex, y0 + h, stroke="#C8643F", width=0.8, dash=[2, 2])
    sx.text("brightness down the line", x0 + 40, y0 + h + 14, 9, "#7D746A", valign="middle")


def inside(poly, p):
    c = False
    for k in range(len(poly)):
        (x1, y1), (x2, y2) = poly[k - 1], poly[k]
        if (y1 > p[1]) != (y2 > p[1]) and p[0] < (x2 - x1) * (p[1] - y1) / (y2 - y1) + x1:
            c = not c
    return c


with sx.doc("bg-shade-seams", 470, 320):
    sx.text("one gradient per face", 125, 20, 11, "#1E1B18", anchor="center", valign="middle", weight="semibold")
    sx.text("the corners interpolated", 355, 20, 11, "#1E1B18", anchor="center", valign="middle", weight="semibold")
    panel(10, False)
    panel(240, True)
