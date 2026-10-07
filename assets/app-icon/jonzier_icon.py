"""Jonziér app icon: a J made of walk-on-spheres steps, glowing in its own heat field.

* The J's centreline is one stem plus two cubic Béziers. Spheres are placed along it the way a walk on
  spheres moves: each centre lies on the previous sphere's boundary (arc-length step = radius).
* The heat field is u = exp(-d / L), d = distance to the J and its accent (the heat source);
  its isotherms are drawn as filled vector bands, like Jonziér's own figures.
Usage: python3 jonzier_icon.py out.svg [variant]
"""

import math
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

TILE_R = 112
BASE = "#1A1240"
BANDS = ["#2A1A63", "#43228A", "#6A2A9E", "#9A3596", "#C9497F"]
STEM = [(300.0, 118.0), (300.0, 300.0)]
HOOK = [(300.0, 300.0), (300.0, 398.0), (246.0, 432.0), (194.0, 432.0)]
TAIL = [(194.0, 432.0), (146.0, 432.0), (118.0, 404.0), (112.0, 368.0)]
ACCENT = [(300.0, 80.0), (350.0, 30.0)]
# optical centring of the mark in the tile
SHIFT = (-2.0, 10.0)


def cubic(p, t):
    a, b, c, d = (1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t**3
    return (a * p[0][0] + b * p[1][0] + c * p[2][0] + d * p[3][0], a * p[0][1] + b * p[1][1] + c * p[2][1] + d * p[3][1])


def centreline(n=900):
    pts = [(STEM[0][0], STEM[0][1] + (STEM[1][1] - STEM[0][1]) * i / 200) for i in range(200)]
    pts += [cubic(HOOK, i / 350) for i in range(350)]
    pts += [cubic(TAIL, i / 350) for i in range(351)]
    return np.array(pts) + np.array(SHIFT)


def sphere_chain(line, r0=60.0, r1=34.0):
    """Centres along the line, each on the previous sphere's boundary; radius tapers r0 -> r1."""
    seg = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    total = seg[-1]
    out, s = [], 0.0
    while s <= total + 1e-6:
        r = r0 + (r1 - r0) * s / total
        out.append((*np.array([np.interp(s, seg, line[:, 0]), np.interp(s, seg, line[:, 1])]), r))
        s += r
    # land the last sphere exactly on the end of the J
    x, y, r = out[-1]
    out[-1] = (line[-1, 0], line[-1, 1], r)
    return out


def field(line):
    acc = np.array([[ACCENT[0][0] + (ACCENT[1][0] - ACCENT[0][0]) * t, ACCENT[0][1] + (ACCENT[1][1] - ACCENT[0][1]) * t] for t in np.linspace(0, 1, 60)]) + np.array(SHIFT)
    src = np.vstack([line[::3], acc])
    xs = np.arange(0, 513, 2.0)
    X, Y = np.meshgrid(xs, xs)
    d = np.full(X.shape, 1e9)
    for chunk in np.array_split(src, 12):
        dd = np.sqrt((X[..., None] - chunk[:, 0]) ** 2 + (Y[..., None] - chunk[:, 1]) ** 2).min(-1)
        d = np.minimum(d, dd)
    return X, Y, np.exp(-d / 95.0)


def svg(variant="rings"):
    line = centreline()
    X, Y, U = field(line)
    cmap = plt.get_cmap("magma")
    levels = np.linspace(0.30, 0.80, 5)
    out = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">',
        f'  <defs><clipPath id="tile"><rect width="512" height="512" rx="{TILE_R}" ry="{TILE_R}"/></clipPath></defs>',
        f'  <rect width="512" height="512" rx="{TILE_R}" ry="{TILE_R}" fill="{BASE}"/>',
        '  <g id="heat-field" clip-path="url(#tile)">',
    ]
    for k, lev in enumerate(levels):
        cs = plt.contourf(X, Y, U, levels=[lev, 10])
        d = " ".join(path_d(p) for p in cs.get_paths() if len(p.vertices))
        plt.close("all")
        col = BANDS[k]
        out.append(f'    <path d="{d}" fill="{col}" fill-rule="nonzero"/>')
    out.append("  </g>")
    chain = sphere_chain(line)
    out.append('  <g id="walk-on-spheres">')
    if variant == "rings":
        for x, y, r in chain:
            out.append(f'    <circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.1f}" fill="none" stroke="#FFFFFF" stroke-opacity="0.38" stroke-width="3.5"/>')
        pts = " ".join(f"{x:.1f},{y:.1f}" for x, y, _ in chain)
        out.append(f'    <polyline points="{pts}" fill="none" stroke="#FFFFFF" stroke-width="16" stroke-linejoin="round" stroke-linecap="round"/>')
        for x, y, _ in chain:
            out.append(f'    <circle cx="{x:.1f}" cy="{y:.1f}" r="13" fill="#FFFFFF"/>')
    else:  # solid beads
        for x, y, r in chain:
            out.append(f'    <circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.1f}" fill="#FFFFFF" stroke="{hexc(cmap(0.25))}" stroke-width="4"/>')
    out.append("  </g>")
    (a, b), (c, d) = [(x + SHIFT[0], y + SHIFT[1]) for x, y in ACCENT]
    out.append(f'  <path d="M{a} {b} L{c} {d}" fill="none" stroke="#FFFFFF" stroke-width="40" stroke-linecap="round"/>')
    out.append("</svg>")
    return "\n".join(out)


def hexc(rgba):
    return "#" + "".join(f"{round(c * 255):02X}" for c in rgba[:3])


def path_d(p):
    s = []
    for (x, y), code in zip(p.vertices, p.codes):
        s.append(f"M{x:.1f} {y:.1f}" if code == 1 else "Z" if code == 79 else f"L{x:.1f} {y:.1f}")
    return " ".join(s)


if __name__ == "__main__":
    open(sys.argv[1], "w").write(svg(sys.argv[2] if len(sys.argv) > 2 else "rings"))
