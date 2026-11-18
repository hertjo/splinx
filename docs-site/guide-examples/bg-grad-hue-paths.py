import colorsys

import numpy as np
from splinx import draw as sx
from splinx.anim.morphs import _from_oklab, _to_oklab

# Blue to yellow mixed four ways. (a) The strips, drawn by Splinx's own gradients with each Method. (b) The colours
# along each strip in the OKLab a-b plane (hue as angle, chroma as distance from the grey centre), computed with the
# same mixing rules; the ring marks the hue circle. (c) OKLab lightness along each strip.
INK, DIM, BLUE, ORANGE, GREEN = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#2B8A3E"
A, B = "#2449D8", "#F4C20D"
METHODS = [("classic", "Classic (RGB)", DIM), ("perceptual", "Perceptual (OKLab)", INK),
           ("hue-clockwise", "Hue Clockwise", GREEN), ("hue-counterclockwise", "Hue Counterclockwise", ORANGE)]


def rgb(h):
    return np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)])


def hue_mix(a, b, t, rising):
    """Splinx's hue mixing: hue, saturation and brightness each change evenly, the hue only rising or falling."""
    (h0, s0, v0), (h1, s1, v1) = colorsys.rgb_to_hsv(*a), colorsys.rgb_to_hsv(*b)
    h0, h1 = h0 * 360, h1 * 360
    short = (h1 - h0 + 180) % 360 - 180
    h1 = h0 + (short % 360 if rising else short % 360 - 360)
    h, s, v = h0 + (h1 - h0) * t, s0 + (s1 - s0) * t, v0 + (v1 - v0) * t
    return np.array(colorsys.hsv_to_rgb((h % 360) / 360, s, v))


def mix(method, t):
    a, b = rgb(A), rgb(B)
    if method == "classic":
        return a + (b - a) * t
    if method == "perceptual":
        p, q = _to_oklab(a), _to_oklab(b)
        return np.clip(_from_oklab(p + (q - p) * t), 0, 1)
    return hue_mix(a, b, t, method == "hue-counterclockwise")


ts = np.linspace(0, 1, 161)
LAB = {m: np.array([_to_oklab(mix(m, t)) for t in ts]) for m, _, _ in METHODS}

with sx.doc("bg-grad-hue-paths", 760, 270):
    # (a) the strips
    x0, w, h = 20, 240, 30
    for k, (m, label, col) in enumerate(METHODS):
        y = 34 + k * 56
        sx.rect(x0, y, w, h, fill=sx.gradient([A, B], method=m), stroke=None)
        sx.text(label, x0, y - 7, 13, col)
    sx.text("(a)", x0, 262, 13, DIM)

    # (b) the a-b plane
    cx, cy, S = 412, 134, 320.0          # centre, points per OKLab unit
    ring, n = 0.305, 240
    for i in range(n):                   # the hue circle, each piece its own colour
        a0, a1 = 2 * np.pi * i / n, 2 * np.pi * (i + 1.06) / n
        col = np.clip(_from_oklab(np.array([0.75, 0.10 * np.cos(a0), 0.10 * np.sin(a0)])), 0, 1)
        pts = [(cx + S * ring * np.cos(a), cy - S * ring * np.sin(a)) for a in (a0, a1)]
        sx.line(*pts[0], *pts[1], stroke="#%02x%02x%02x" % tuple(int(round(c * 255)) for c in col), width=4.5, cap="butt")
    sx.line(cx - S * 0.35, cy, cx + S * 0.35, cy, stroke="#D9DBE5", width=0.6)
    sx.line(cx, cy - S * 0.35, cx, cy + S * 0.35, stroke="#D9DBE5", width=0.6)
    sx.tex("$a$", cx + S * 0.35 + 5, cy + 4, 13, DIM)
    sx.tex("$b$", cx + 6, cy - S * 0.35 + 6, 13, DIM)
    for m, label, col in METHODS:
        sx.polyline([(cx + S * l[1], cy - S * l[2]) for l in LAB[m]], stroke=col, width=1.8)
    for c in (A, B):                      # the two stops, filled with their own colours
        lab = _to_oklab(rgb(c))
        sx.circle(cx + S * lab[1], cy - S * lab[2], 4.6, fill=c, stroke=INK, width=1.2)
    sx.text("(b)", cx - S * 0.35, 262, 13, DIM)

    # (c) OKLab lightness along each strip
    px, py, pw, ph = 572, 34, 168, 170
    L0, L1 = 0.40, 0.95
    X = lambda t: px + pw * t
    Y = lambda L: py + ph * (L1 - L) / (L1 - L0)
    sx.rect(px, py, pw, ph, fill=None, stroke="#D9DBE5", width=0.6)
    for m, label, col in METHODS:
        sx.polyline([(X(t), Y(l[0])) for t, l in zip(ts, LAB[m])], stroke=col, width=1.8)
    sx.tex("$t$", px + pw + 6, py + ph + 4, 13, DIM)
    sx.tex("$L$", px, py - 8, 13, DIM)
    for v in (0.5, 0.9):
        sx.text(f"{v:.1f}", px - 6, Y(v) + 4.5, 12, DIM, anchor="right")
    sx.text("(c)", px, 262, 13, DIM)
