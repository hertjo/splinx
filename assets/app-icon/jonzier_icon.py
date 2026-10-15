"""Jonziér app icon: a J that is drawn as a wireframe at the top and rendered as a shaded surface by the hook.

The J is a tube of constant radius around a centreline (a straight stem and a half-circle hook). Its surface is
tessellated into small patches shaded as a cylinder lit from the upper left; the patches fade in along the letter
while the wireframe (longitudinal lines and rings) fades out, so the letter reads as a construction grid turning
into a finished figure. A faint drafting grid on the tile fades the same way. The accent is a cubic Bézier curve
drawn the way an editor shows it: anchors as squares, handles as thin lines, control points as dots.

    python3 jonzier_icon.py jonzier.svg              the full icon (512 viewBox)
    python3 jonzier_icon.py jonzier-small.svg small  the simplified icon for 16-48 px
"""
import sys

import numpy as np

TILE, RX = 512, 112
INK = "#11163A"          # the tile
GRID = "#FFFFFF"         # drafting grid (very faint)
WIRE = "#A9B4F5"         # the wireframe on the tile
MINT = "#2FBF8F"         # control points
SHADES = [(0.0, (22, 30, 92)), (0.35, (43, 63, 196)), (0.7, (110, 132, 240)), (0.9, (196, 205, 252)),
          (1.0, (255, 255, 255))]
R = 39.0                 # tube radius
STEM_TOP, STEM_BOT, X = 104.0, 312.0, 300.0
HOOK_C, HOOK_R = (224.0, 312.0), 76.0
LIGHT = np.array([-0.45, -0.55, 0.70])
LIGHT = LIGHT / np.linalg.norm(LIGHT)


def centreline(n=420):
    """Points, unit tangents and arc-length parameter s in [0, 1] along the J (stem, then the hook)."""
    stem_len = STEM_BOT - STEM_TOP
    hook_len = np.pi * HOOK_R
    total = stem_len + hook_len
    pts, tans = [], []
    for u in np.linspace(0, total, n):
        if u <= stem_len:
            pts.append((X, STEM_TOP + u))
            tans.append((0.0, 1.0))
        else:
            a = (u - stem_len) / HOOK_R  # 0 → π, from the right side through the bottom to the left
            pts.append((HOOK_C[0] + HOOK_R * np.cos(a), HOOK_C[1] + HOOK_R * np.sin(a)))
            tans.append((-np.sin(a), np.cos(a)))
    return np.array(pts), np.array(tans), np.linspace(0, 1, n)


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def shade(v, normal2d):
    """Brightness of the cylinder at cross position v in [-1, 1] (screen normal direction normal2d)."""
    nz = np.sqrt(max(0.0, 1 - v * v))
    n = np.array([v * normal2d[0], v * normal2d[1], nz])
    lam = max(0.0, float(n @ LIGHT))
    h = LIGHT + np.array([0, 0, 1.0])
    spec = max(0.0, float(n @ (h / np.linalg.norm(h)))) ** 60
    return min(1.0, 0.12 + 0.74 * lam + 0.18 * spec)


def colour(b):
    for (t0, c0), (t1, c1) in zip(SHADES, SHADES[1:]):
        if b <= t1:
            f = (b - t0) / (t1 - t0)
            return "#%02X%02X%02X" % tuple(int(round(c0[i] + f * (c1[i] - c0[i]))) for i in range(3))
    return "#FFFFFF"


def f2(x):
    return f"{x:.2f}"


def surface(pts, tans, s, fade=True, bands=28):
    """Shaded patches of the tube; each patch strokes itself in its own colour to hide seams."""
    out = []
    vs = np.linspace(-1, 1, bands + 1)
    normals = np.c_[-tans[:, 1], tans[:, 0]]  # left of the direction of travel
    for i in range(len(pts) - 1):
        a = smooth(0.18, 0.62, s[i]) if fade else 1.0
        if a <= 0.01:
            continue
        for j in range(bands):
            v0, v1 = vs[j], vs[j + 1]
            # a cylinder seen from the front: cross position w = R sin(theta), patches even in theta
            w0, w1 = R * np.sin(np.pi / 2 * v0), R * np.sin(np.pi / 2 * v1)
            q = [pts[i] + w0 * normals[i], pts[i + 1] + w0 * normals[i + 1],
                 pts[i + 1] + w1 * normals[i + 1], pts[i] + w1 * normals[i]]
            c = colour(shade(np.sin(np.pi / 2 * (v0 + v1) / 2), normals[i]))
            d = "M" + " L".join(f"{f2(x)},{f2(y)}" for x, y in q) + " Z"
            out.append(f'<path d="{d}" fill="{c}" stroke="{c}" stroke-width="0.6" fill-opacity="{a:.3f}" '
                       f'stroke-opacity="{a:.3f}"/>')
    return out


def wireframe(pts, tans, s):
    """Longitudinal lines and rings, fading from the tile's lavender to fine white lines on the surface."""
    out = []
    normals = np.c_[-tans[:, 1], tans[:, 0]]
    # longitudinal lines, split into short runs so their opacity can follow s
    for th in np.linspace(-np.pi / 2, np.pi / 2, 9):
        w = R * np.sin(th)
        line = pts + w * normals
        for i in range(0, len(pts) - 6, 6):
            a = 0.95 - 0.65 * smooth(0.3, 0.8, s[i])
            col = WIRE if s[i] < 0.5 else "#FFFFFF"
            seg = line[i:i + 7]
            d = "M" + " L".join(f"{f2(x)},{f2(y)}" for x, y in seg)
            out.append(f'<path d="{d}" fill="none" stroke="{col}" stroke-width="{1.5 - 0.7 * s[i]:.2f}" '
                       f'stroke-opacity="{a:.3f}" stroke-linecap="round"/>')
    # rings: half ellipses (the far side hidden), as if seen slightly from above
    for i in range(0, len(pts), 14):
        a = 0.95 - 0.65 * smooth(0.3, 0.8, s[i])
        col = WIRE if s[i] < 0.5 else "#FFFFFF"
        th = np.linspace(-np.pi / 2, np.pi / 2, 25)
        ring = [pts[i] + R * np.sin(t) * normals[i] + 0.28 * R * np.cos(t) * tans[i] for t in th]
        d = "M" + " L".join(f"{f2(x)},{f2(y)}" for x, y in ring)
        out.append(f'<path d="{d}" fill="none" stroke="{col}" stroke-width="{1.4 - 0.6 * s[i]:.2f}" '
                   f'stroke-opacity="{a:.3f}"/>')
    # the open top end, a full ellipse in the wireframe colour
    th = np.linspace(0, 2 * np.pi, 49)
    top = [pts[0] + R * np.sin(t) * np.array([1.0, 0]) + 0.28 * R * np.cos(t) * np.array([0, 1.0]) for t in th]
    out.append('<path d="M' + " L".join(f"{f2(x)},{f2(y)}" for x, y in top) +
               f' Z" fill="none" stroke="{WIRE}" stroke-width="1.6"/>')
    return out


def cap(pts, tans):
    """The rendered end of the hook: a disc shaded like the tube's end."""
    p, t = pts[-1], tans[-1]
    rot = f'transform="rotate({np.degrees(np.arctan2(t[1], t[0])) + 90:.2f} {f2(p[0])} {f2(p[1])})"'
    return [f'<ellipse cx="{f2(p[0])}" cy="{f2(p[1])}" rx="{R:.2f}" ry="{0.28 * R:.2f}" fill="{colour(0.3)}" {rot}/>',
            f'<ellipse cx="{f2(p[0] - 0.12 * R)}" cy="{f2(p[1] - 0.03 * R)}" rx="{0.7 * R:.2f}" ry="{0.16 * R:.2f}" '
            f'fill="{colour(0.5)}" {rot}/>',
            f'<ellipse cx="{f2(p[0])}" cy="{f2(p[1])}" rx="{R:.2f}" ry="{0.28 * R:.2f}" fill="none" stroke="#FFFFFF" '
            f'stroke-width="1" stroke-opacity="0.35" {rot}/>']


def drafting_grid():
    """A faint square grid on the tile, strongest at the top left, gone by the bottom right."""
    out = []
    for k in range(32, TILE, 32):
        a = 0.09 * (1 - smooth(120, 470, k))
        out.append(f'<path d="M{k},0 V{TILE}" stroke="{GRID}" stroke-width="1" stroke-opacity="{a:.3f}"/>')
        out.append(f'<path d="M0,{k} H{TILE}" stroke="{GRID}" stroke-width="1" stroke-opacity="{a:.3f}"/>')
    return out


def accent(detail=True):
    """A cubic Bézier stroke above the stem, with its anchors, handles and control points."""
    A, C1, C2, B = (318.0, 84.0), (336.0, 36.0), (374.0, 82.0), (398.0, 32.0)
    out = [f'<path d="M{A[0]},{A[1]} C{C1[0]},{C1[1]} {C2[0]},{C2[1]} {B[0]},{B[1]}" fill="none" stroke="#FFFFFF" '
           f'stroke-width="{13 if detail else 18}" stroke-linecap="round"/>']
    if detail:
        for p, c in ((A, C1), (B, C2)):
            out.append(f'<path d="M{p[0]},{p[1]} L{c[0]},{c[1]}" stroke="#FFFFFF" stroke-width="1.6" stroke-opacity="0.7"/>')
            out.append(f'<circle cx="{c[0]}" cy="{c[1]}" r="6" fill="{MINT}"/>')
        for p in (A, B):
            out.append(f'<rect x="{p[0] - 7}" y="{p[1] - 7}" width="14" height="14" fill="#FFFFFF" stroke="{INK}" '
                       f'stroke-width="2.5"/>')
    return out


def svg(small=False):
    pts, tans, s = centreline()
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {TILE} {TILE}">',
             f'<defs><clipPath id="tile"><rect width="{TILE}" height="{TILE}" rx="{RX}"/></clipPath></defs>',
             f'<rect width="{TILE}" height="{TILE}" rx="{RX}" fill="{INK}"/>', '<g clip-path="url(#tile)">']
    mark = ['<g transform="translate(16 12)">']
    if small:
        mark += surface(pts, tans, s, fade=False, bands=16) + cap(pts, tans)
    else:
        parts += drafting_grid()
        mark += surface(pts, tans, s) + cap(pts, tans) + wireframe(pts, tans, s)
    body = mark + accent(detail=not small) + ["</g>"]
    if small:  # bigger and centred, for 16-48 px
        body = ['<g transform="translate(256 256) scale(1.16) translate(-268 -237)">'] + body + ["</g>"]
    parts += body + ["</g>", "</svg>"]
    return "\n".join(parts) + "\n"


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "jonzier.svg"
    with open(out, "w") as fh:
        fh.write(svg(small=len(sys.argv) > 2 and sys.argv[2] == "small"))
