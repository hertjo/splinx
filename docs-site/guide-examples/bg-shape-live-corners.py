import numpy as np
from splinx import draw as sx

# A rounded rectangle (60 x 60, corner radius 14) stretched to 2.5 times its width three ways. As a plain path, the
# corners stretch into quarter ellipses. As a live rectangle the stretch goes into its width, so the corners stay
# circular: by default they keep their radius, with Scale Corners on they grow by the mean scale sqrt(2.5).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
K = 0.5522847498307936


def rounded(x, y, w, h, rx, ry):
    """Outline points of a rectangle with elliptical corners (rx, ry)."""
    pts = []
    for cx, cy, a0 in [(x + w - rx, y + ry, -90), (x + w - rx, y + h - ry, 0), (x + rx, y + h - ry, 90), (x + rx, y + ry, 180)]:
        a = np.radians(np.linspace(a0, a0 + 90, 24))
        pts += list(zip(cx + rx * np.cos(a), cy + ry * np.sin(a)))
    return np.array(pts)


S, R, H = 2.5, 14.0, 60.0
with sx.doc("bg-shape-live-corners", 640, 130):
    y = 20
    sx.poly(rounded(14, y, H, H, R, R), closed=True, fill="#EEF1FB", stroke=BLUE, width=1.4)
    sx.text("original", 14 + H / 2, 118, 13, DIM, anchor="center")
    cases = [(100, R * S, R, "plain path"), (285, R, R, "live"), (470, R * np.sqrt(S), R * np.sqrt(S), "live, Scale Corners")]
    for x, rx, ry, name in cases:
        sx.poly(rounded(x, y, H * S, H, rx, ry), closed=True, fill="#EEF1FB", stroke=BLUE, width=1.4)
        sx.text(name, x + H * S / 2, 118, 13, DIM, anchor="center")
    # mark one corner of each: the corner's horizontal and vertical extent
    for x, rx, ry, _ in [(14, R, R, "")] + cases:
        sx.line(x, y + ry, x, y, stroke=ORANGE, width=1.6)
        sx.line(x, y, x + rx, y, stroke=ORANGE, width=1.6)
