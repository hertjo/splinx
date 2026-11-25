import math
import numpy as np
from PIL import Image

from splinx import draw as sx

# The still life's Blender camera as the Splinx stage camera, with the numbers the import set.
# (a) The pinhole from the side, to one scale: the view cone from the eye, the target plane at the eye distance d, the
#     height 2d tan(φ/2) the vertical field of view φ shows there, and the artboard of height h it is enlarged to fill:
#     the zoom.
# (b) The enlargement d/(d − z) of a point at view depth z: 1 on the target plane, growing towards the eye.
# (c) The camera's numbers as the import set them on the scene.
INK, DIM, LINE, CARD, PAPER = "#16143C", "#6C6A8E", "#E5E4EF", "#FFFFFF", "#F7F3EA"
ORANGE, SKY, VIOLET = "#E8590C", "#1EAAF3", "#6B67EE"         # the quantity explained, the camera, the file
AW, AH = 640, 360
MATH = 13


def panel(x, y, w, h, letter):
    sx.rect(x + 2, y + 3, w, h, radius=12, fill="#16143C", stroke=None, opacity=6)
    sx.rect(x, y, w, h, radius=12, fill=CARD, stroke=LINE, width=0.8)
    sx.text(letter, x + 16, y + 26, 13, INK, weight="bold")


def tex(s, x, y, col=INK, anchor="left", valign="baseline", size=MATH):
    return sx.tex(s, x, y, size, color=col, anchor=anchor, valign=valign)


def dimension(x0, y0, x1, y1, col=INK):
    """A dimension line with end ticks across it."""
    sx.line(x0, y0, x1, y1, stroke=col, width=0.8)
    dx, dy = x1 - x0, y1 - y0
    n = math.hypot(dx, dy)
    tx, ty = -dy / n * 5, dx / n * 5
    for x, y in ((x0, y0), (x1, y1)):
        sx.line(x - tx, y - ty, x + tx, y + ty, stroke=col, width=0.9)


with sx.doc("camera", AW, AH):
    room = sx.import_scene("still-life.glb", animation=False)
    cam = room.camera["params"]
d, phi, zoom = cam["eyeDistance"], math.radians(cam["perspective"]), cam["zoom"] / 100
shown = 2 * d * math.tan(phi / 2)
print(f"d = {d:.1f} pt, phi = {math.degrees(phi):.2f} deg, 2 d tan(phi/2) = {shown:.1f} pt, h / that = {AH / shown:.3f}, "
      f"zoom = {zoom:.3f}")
blender = Image.open("still-life-blender.jpg").convert("RGB")

with sx.doc("bg-import-camera", 980, 660):
    sx.rect(0, 0, 980, 660, fill=PAPER, stroke=None)
    # (a) the pinhole and the artboard, to one scale
    panel(20, 20, 940, 320, "a")
    k = 0.58
    ex, ey = 70, 180
    tx = ex + k * d
    half = k * shown / 2
    cone = sx.gradient([SKY, "#FFFFFF"], angle=0)
    sx.poly([(ex, ey), (tx, ey - half), (tx, ey + half)], closed=True, fill=cone, stroke=None, opacity=35)
    sx.line(ex, ey, tx, ey - half, stroke=SKY, width=1.1)
    sx.line(ex, ey, tx, ey + half, stroke=SKY, width=1.1)
    sx.line(ex, ey, tx + 18, ey, stroke=DIM, width=0.6, dash=[3, 3])
    # the target plane: a framed rectangle, seen a little from the side
    sx.poly([(tx - 6, ey - half + 6), (tx + 6, ey - half - 6), (tx + 6, ey + half - 6), (tx - 6, ey + half + 6)], closed=True,
            fill="#FFFFFF", stroke=INK, width=1.2, opacity=90)
    sx.circle(ex, ey, 5, fill=INK, stroke="#FFFFFF", width=1.4)
    tex(r"$\text{eye}$", ex - 12, ey, DIM, anchor="right", valign="middle", size=11)
    r = 52
    sx.poly([(ex + r * math.cos(a), ey + r * math.sin(a)) for a in np.linspace(-phi / 2, phi / 2, 32)], stroke=SKY, width=1.2)
    tex(rf"$\varphi = {math.degrees(phi):.1f}^\circ$", ex + r + 10, ey - 8, SKY)
    dimension(ex, ey + half + 30, tx, ey + half + 30)
    tex(rf"$d = {d:.0f}\,\mathrm{{pt}}$", (ex + tx) / 2, ey + half + 50, anchor="center")
    dimension(tx + 22, ey - half, tx + 22, ey + half)
    tex(rf"$2d\tan\tfrac{{\varphi}}{{2}} = {shown:.1f}\,\mathrm{{pt}}$", tx + 32, ey, valign="middle")
    # the artboard, to the same scale, showing the frame the camera makes
    bh = k * AH
    bw = bh * AW / AH
    bx, by = 560, ey - bh / 2
    sx.rect(bx + 2, by + 3, bw, bh, radius=3, fill=INK, stroke=None, opacity=10)
    sx.image(np.asarray(blender.resize((int(bw * 2), int(bh * 2)))), bx, by, bw, bh, smooth=True)
    sx.rect(bx, by, bw, bh, radius=3, fill=None, stroke=INK, width=1.0)
    for y0, y1 in ((ey - half, by), (ey + half, by + bh)):
        sx.line(tx + 8, y0, bx - 4, y1, stroke=SKY, width=0.7, dash=[2, 3])
    dimension(bx + bw + 16, by, bx + bw + 16, by + bh)
    tex(rf"$h = {AH}\,\mathrm{{pt}}$", bx + bw + 16, by + bh + 34, anchor="right")
    # the zoom: the enlargement from the target plane to the artboard, in the accent
    cx = (tx + 150 + bx) / 2
    sx.rect(cx - 44, ey - 16, 88, 32, radius=16, fill=ORANGE, stroke=None)
    tex(rf"$\times\,{AH / shown:.3f}$", cx, ey, "#FFFFFF", anchor="center", valign="middle", size=14)
    tex(rf"$\text{{zoom}} = \dfrac{{h}}{{2d\tan(\varphi/2)}} = {100 * AH / shown:.1f}\,\%$", bx, by + bh + 34, ORANGE)
    # (b) enlargement against depth
    panel(20, 360, 330, 280, "b")
    px, py, pw, ph = 70, 400, 250, 190
    lo, hi = -d, 0.75 * d
    Z = lambda z: px + pw * (z - lo) / (hi - lo)
    M = lambda v: py + ph * (1 - v / 4.0)
    sx.rect(Z(0), py, Z(hi) - Z(0), ph, fill=SKY, stroke=None, opacity=8)
    tex(r"$\text{nearer the eye}$", Z(hi), py - 8, SKY, anchor="right", size=10)
    for v in (1, 2, 3, 4):
        sx.line(px, M(v), px + pw, M(v), stroke=LINE, width=0.6)
        tex(rf"${v}$", px - 8, M(v), DIM, anchor="right", valign="middle", size=10)
    for z in (-200, -100, 0, 100):
        sx.line(Z(z), py, Z(z), py + ph, stroke=LINE, width=0.6)
        tex(rf"${z}$", Z(z), py + ph + 14, DIM, anchor="center", size=10)
    sx.line(px, py + ph, px + pw, py + ph, stroke=INK, width=0.9)
    sx.line(px, py, px, py + ph, stroke=INK, width=0.9)
    zs = np.linspace(lo, hi, 300)
    m = d / (d - zs)
    pts = [(Z(z), M(v)) for z, v in zip(zs, m)]
    sx.poly(pts + [(Z(hi), M(0)), (Z(lo), M(0))], closed=True, fill=ORANGE, stroke=None, opacity=10)
    sx.poly(pts, stroke=ORANGE, width=2.2)
    sx.circle(Z(0), M(1), 4.5, fill=ORANGE, stroke="#FFFFFF", width=1.5)
    tex(r"$\text{target plane}$", Z(0) - 8, M(1) - 10, INK, anchor="right", size=10)
    tex(r"$z\ (\mathrm{pt})$", px + pw, py + ph + 30, INK, anchor="right", size=11)
    tex(r"$\dfrac{d}{d - z}$", px + 6, py + 8, INK, valign="top", size=12)
    # (c) the numbers the import set on the scene's camera
    panel(370, 360, 590, 280, "c")
    rows = [(r"\text{tilt}\ \theta_x", f"{cam['rotateX']:.2f}^\\circ"), (r"\text{turn}\ \theta_z", f"{cam['rotateZ']:.2f}^\\circ"),
            (r"\text{field of view}\ \varphi", f"{cam['perspective']:.2f}^\\circ"),
            (r"\text{eye distance}\ d", f"{d:.1f}\\,\\mathrm{{pt}}"),
            (r"\text{target}", f"({cam['targetX']:.1f},\\ {cam['targetY']:.1f},\\ {cam['targetZ']:.1f})\\,\\mathrm{{pt}}"),
            (r"\text{zoom}", f"{100 * zoom:.1f}\\,\\%")]
    for k_, (name, value) in enumerate(rows):
        y = 418 + 34 * k_
        sx.line(400, y + 12, 930, y + 12, stroke=LINE, width=0.6)
        tex(f"${name}$", 404, y, DIM, size=12)
        tex(f"${value}$", 926, y, ORANGE if k_ == 5 else INK, anchor="right", size=12)
