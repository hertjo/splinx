import math
import numpy as np
from splinx import draw as sx

# Culling as the renderer does it, in document space: the screen, turned by the view's rotation, is mapped back to
# the document and replaced by its axis-aligned bounding box (the visible rectangle). An object is drawn when its
# painted bounds, grown by 2 pixels, meet that rectangle; a group whose bounds miss it is skipped with everything
# inside, unvisited. Objects in the box's corners are drawn although they are off screen.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(7)
CX, CY, VW, VH, ROT = 300, 120, 230, 130, math.radians(24)

def turn(x, y):
    c, s = math.cos(ROT), math.sin(ROT)
    return (CX + c * x - s * y, CY + s * x + c * y)

screen = [turn(-VW / 2, -VH / 2), turn(VW / 2, -VH / 2), turn(VW / 2, VH / 2), turn(-VW / 2, VH / 2)]
xs, ys = [p[0] for p in screen], [p[1] for p in screen]
vis = (min(xs), min(ys), max(xs), max(ys))

def inside_screen(x, y):
    c, s = math.cos(-ROT), math.sin(-ROT)
    dx, dy = x - CX, y - CY
    u, v = c * dx - s * dy, s * dx + c * dy
    return abs(u) <= VW / 2 and abs(v) <= VH / 2

def meets(b, r):
    return b[0] <= r[2] and b[2] >= r[0] and b[1] <= r[3] and b[3] >= r[1]

with sx.doc("bg-culling", 680, 300):
    sx.rect(vis[0], vis[1], vis[2] - vis[0], vis[3] - vis[1], fill=None, stroke=BLUE, width=1.2, dash=[4, 3])
    sx.poly(screen, closed=True, fill=None, stroke=INK, width=1.4)
    pad = 2.0
    for _ in range(70):
        x, y = rng.uniform(20, 610), rng.uniform(10, 238)
        w, h = rng.uniform(8, 20), rng.uniform(8, 20)
        if 540 <= x <= 680 and 118 <= y <= 236:
            continue
        b = (x - pad, y - pad, x + w + pad, y + h + pad)
        if not meets(b, vis):
            sx.rect(x, y, w, h, radius=2, fill=None, stroke="#B9BDCC", width=0.9, dash=[2, 2])
        elif any(inside_screen(x + w * i / 6, y + h * j / 6) for i in range(7) for j in range(7)) or any(x <= px <= x + w and y <= py <= y + h for px, py in screen):
            sx.rect(x, y, w, h, radius=2, fill="#EEF1FB", stroke=BLUE, width=1.0)
        else:
            sx.rect(x, y, w, h, radius=2, fill="#FDF0E7", stroke=ORANGE, width=1.0)
    # a group off to the side: its bounds miss, so none of its children are visited
    gx, gy = 580, 150
    sx.rect(gx - 6, gy - 6, 82, 66, radius=3, fill=None, stroke=DIM, width=1.0, dash=[4, 3])
    for dx, dy in ((0, 0), (26, 4), (50, 0), (6, 30), (34, 34)):
        sx.rect(gx + dx, gy + dy, 18, 16, radius=2, fill=None, stroke="#B9BDCC", width=0.9, dash=[2, 2])
    sx.text("a group, skipped whole", 676, gy - 20, 13, DIM, anchor="right", valign="middle")
    ly = 270
    items = [("#EEF1FB", BLUE, None, "on screen, drawn"), ("#FDF0E7", ORANGE, None, "off screen, drawn"),
             (None, "#B9BDCC", [2, 2], "culled")]
    x = 30
    for fill, stroke, dash, lab in items:
        sx.rect(x, ly - 7, 14, 14, radius=2, fill=fill, stroke=stroke, width=1.0, dash=dash)
        sx.text(lab, x + 22, ly, 13, INK, valign="middle")
        x += 142
    sx.line(x + 10, ly, x + 36, ly, stroke=INK, width=1.4)
    sx.text("screen", x + 42, ly, 13, INK, valign="middle")
    sx.line(x + 100, ly, x + 126, ly, stroke=BLUE, width=1.2, dash=[4, 3])
    sx.text("visible box", x + 132, ly, 13, INK, valign="middle")
