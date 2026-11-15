# Examples for splinx.geo.shapes. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% polygon
from splinx import draw as sx

with sx.doc("geo-shapes-polygon", 340, 110):
    for i, n in enumerate([3, 4, 5, 6, 8]):
        x = 40 + 65 * i
        sx.polygon(x, 50, 26, n, fill="#DDEFFA", stroke="#3B5BDB", width=1.4)
        sx.tex(f"$n={n}$", x, 94, 9, anchor="center")

# %% star
from splinx import draw as sx

with sx.doc("geo-shapes-star", 340, 110):
    for i, (n, inner) in enumerate([(5, 0.42), (5, 0.6), (6, 0.5), (8, 0.35), (12, 0.75)]):
        x = 40 + 65 * i
        sx.star(x, 50, 27, n, inner=inner, fill="#3B5BDB", stroke=None)
        sx.tex(f"${n},\\ {inner:g}$", x, 94, 8, anchor="center")

# %% ellipse
from splinx import draw as sx

with sx.doc("geo-shapes-ellipse", 300, 150):
    sx.ellipse(80, 70, 60, 30, fill="#DDEFFA", stroke="#3B5BDB", width=1.4)
    sx.ellipse(210, 70, 30, 55, fill="#3B5BDB", stroke=None)
    sx.text("rx 60, ry 30", 80, 132, 9, "#6C6A8E", anchor="center")
    sx.text("rx 30, ry 55", 210, 140, 9, "#6C6A8E", anchor="center")

# %% arc
from splinx import draw as sx

with sx.doc("geo-shapes-arc", 300, 140):
    sx.arc(80, 75, 50, 0, 270, stroke="#3B5BDB", width=2.5)        # anticlockwise from 0° to 270°
    sx.arc(210, 75, 50, 90, -90, stroke="#E8862A", width=2.5)      # end < start: clockwise
    sx.text("0° → 270°", 80, 135, 9, "#6C6A8E", anchor="center")
    sx.text("90° → −90°", 210, 135, 9, "#6C6A8E", anchor="center")

# %% sector
from splinx import draw as sx

with sx.doc("geo-shapes-sector", 300, 150):
    shares = [(90, 200, "#3B5BDB"), (200, 300, "#E8862A"), (300, 450, "#B9C3F7")]
    for a, b, col in shares:
        sx.sector(80, 75, 55, a, b, fill=col, stroke="#FFFFFF", width=1.5)               # a pie
        sx.sector(220, 75, 55, a, b, inner=30, fill=col, stroke="#FFFFFF", width=1.5)    # a ring (donut)

# %% annulus
from splinx import draw as sx

with sx.doc("geo-shapes-annulus", 260, 140):
    sx.rect(20, 60, 220, 20, fill="#E8862A", stroke=None)          # shows through the hole
    sx.annulus(130, 70, 55, 30, fill="#3B5BDB", stroke="#16143C", width=1)

# %% angle
from splinx import draw as sx

A, B, C = (40, 160), (240, 160), (40, 40)
with sx.doc("geo-shapes-angle", 280, 190):
    sx.poly([A, B, C], closed=True, stroke="#16143C", width=1.2)
    sx.angle(A, B, C, r=16)                                          # a right angle: a square
    sx.angle(B, C, A, r=28, label=r"$\alpha$", col="#E8862A")
    sx.angle(C, A, B, r=20, label=r"$\beta$", col="#3B5BDB")
