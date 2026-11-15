import math
from splinx import draw as sx

# Left: a cylindrical layout seen from above. A step d(phi) covers rho d(phi) at distance rho from the axis but
# R d(phi) in the layout. Right: a sphere. The circle of latitude at polar angle theta has radius R sin(theta), so a
# step d(phi) there covers R sin(theta) d(phi), again stretched to R d(phi) in the layout.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def oval(cx, cy, rx, ry, **look):
    sx.poly([(cx + rx * math.cos(2 * math.pi * k / 128), cy + ry * math.sin(2 * math.pi * k / 128)) for k in range(128)],
            closed=True, **look)

with sx.doc("bg-uv-squeeze", 660, 250):
    # cylinder from above
    cx, cy, R, rho = 150, 125, 92, 50
    a0, a1 = -72, -22
    sx.poly([(cx, cy)] + [(cx + R * math.cos(math.radians(a0 + (a1 - a0) * k / 40)),
                           cy - R * math.sin(math.radians(a0 + (a1 - a0) * k / 40))) for k in range(41)],
            closed=True, fill="#EEF1FB", stroke=None)
    oval(cx, cy, R, R, fill=None, stroke=INK, width=1.2)
    oval(cx, cy, rho, rho, fill=None, stroke=DIM, width=0.9, dash=[3, 2])
    for a in (a0, a1):
        t = math.radians(a)
        sx.line(cx, cy, cx + R * math.cos(t), cy - R * math.sin(t), stroke=DIM, width=0.9)
    sx.arc(cx, cy, R, a0, a1, stroke=BLUE, width=2.2)
    sx.arc(cx, cy, rho, a0, a1, stroke=ORANGE, width=2.2)
    sx.dot(cx, cy, 2.4, col=INK)
    m = math.radians((a0 + a1) / 2)
    sx.tex(r"$R\,\mathrm{d}\varphi$", cx + 88, cy + 80, 13, BLUE, valign="middle")
    sx.tex(r"$\rho\,\mathrm{d}\varphi$", cx + (rho + 20) * math.cos(m), cy - (rho + 20) * math.sin(m), 13, ORANGE,
           anchor="center", valign="middle")
    sx.arc(cx, cy, 16, a0, a1, stroke=INK, width=0.9)
    sx.tex(r"$\mathrm{d}\varphi$", cx + 24, cy - 6, 13, INK, valign="middle")

    # sphere from the side
    sx_, sy, S = 500, 125, 92
    th = math.radians(42)
    yl = sy - S * math.cos(th)
    rl = S * math.sin(th)
    oval(sx_, sy, S, S, fill=None, stroke=INK, width=1.2)
    oval(sx_, sy, S, S * 0.18, fill=None, stroke=DIM, width=0.9, dash=[3, 2])
    oval(sx_, yl, rl, rl * 0.18, fill=None, stroke=ORANGE, width=1.6)
    sx.line(sx_, sy + S + 8, sx_, sy - S - 8, stroke=DIM, width=0.9, dash=[3, 2])
    px = sx_ + rl
    sx.line(sx_, sy, px, yl, stroke=INK, width=1.0)
    sx.line(sx_, yl, px, yl, stroke=ORANGE, width=1.2)
    sx.dot(sx_, sy, 2.4, col=INK)
    sx.dot(px, yl, 2.6, col=ORANGE)
    sx.arc(sx_, sy, 26, 90 - math.degrees(th), 90, stroke=INK, width=0.9)
    sx.tex(r"$\theta$", sx_ + 9, sy - 36, 13, INK, valign="middle")
    sx.tex("$R$", sx_ + rl / 2 + 10, (sy + yl) / 2 + 8, 13, INK, valign="middle")
    sx.tex(r"$R\sin\theta$", sx_ + rl + 14, yl + 2, 13, ORANGE, valign="middle")
    sx.text("equator", sx_ - S - 10, sy, 13, DIM, anchor="right", valign="middle")
