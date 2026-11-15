import math
from splinx import draw as sx

# The unit square and a letter F under four affine maps. The determinant is the factor by which areas change;
# a negative determinant flips the F.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
U = 50
SQUARE = [(0, 0), (1, 0), (1, 1), (0, 1)]
F = [(0.25, 0.85), (0.42, 0.85), (0.42, 0.58), (0.65, 0.58), (0.65, 0.44), (0.42, 0.44), (0.42, 0.3),
     (0.75, 0.3), (0.75, 0.15), (0.25, 0.15)]

def panel(ox, oy, M, top, bottom):
    a, b, c, d = M  # [a, b, c, d] as Splinx writes it: x' = a x + c y, y' = b x + d y, page coordinates (y down)
    put = lambda p: (ox + U * (a * p[0] + c * p[1]), oy + U * (b * p[0] + d * p[1]))
    sx.poly([(ox + U * x, oy + U * y) for x, y in SQUARE], closed=True, stroke=DIM, width=0.9, dash=[2, 2])
    sx.poly([put(p) for p in SQUARE], closed=True, fill="#EEF1FB", stroke=BLUE, width=1.4)
    for k in (0.5,):
        sx.line(put((k, 0)), put((k, 1)), stroke=BLUE, width=0.6)
        sx.line(put((0, k)), put((1, k)), stroke=BLUE, width=0.6)
    sx.poly([put(p) for p in F], closed=True, fill="#FDF0E7", stroke=ORANGE, width=1.2)
    sx.dot(ox, oy, 2.4, col=INK)
    mid = ox + U / 2 * (1 if a > 0 else -1)
    sx.tex(top, mid, 136, 14, INK, anchor="center")
    sx.tex(bottom, mid, 160, 13, DIM, anchor="center")

with sx.doc("bg-affine-maps", 680, 176):
    th = math.radians(30)
    # R, S and H as on the page: a rotation by +30 degrees turns counter-clockwise on screen
    panels = [
        ((1, 0, 0, 1), r"$I$", r"$\det = 1$"),
        ((math.cos(th), -math.sin(th), math.sin(th), math.cos(th)), r"$R_{30^\circ}$", r"$\det = 1$"),
        ((1.5, 0, 0, 0.6), r"$S$", r"$\det = 0.9$"),
        ((1, 0, 0.6, 1), r"$H_{0.6}$", r"$\det = 1$"),
        ((-1, 0, 0, 1), r"$s_x = -1$", r"$\det = -1$"),
    ]
    xs = [40, 168, 296, 436, 614]
    for ox, (M, top, bottom) in zip(xs, panels):
        panel(ox, 44, M, top, bottom)
