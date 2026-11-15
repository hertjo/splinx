import numpy as np
from splinx import draw as sx

# a triangle's Euler line and nine-point circle: O, N, G and H collinear, N halfway between O and H
A, B, C = np.array([70.0, 230.0]), np.array([330.0, 230.0]), np.array([120.0, 50.0])
def circum(a, b, c):
    d = 2 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]))
    ux = ((a @ a) * (b[1] - c[1]) + (b @ b) * (c[1] - a[1]) + (c @ c) * (a[1] - b[1])) / d
    uy = ((a @ a) * (c[0] - b[0]) + (b @ b) * (a[0] - c[0]) + (c @ c) * (b[0] - a[0])) / d
    return np.array([ux, uy])
def foot(p, a, b):
    d = b - a
    return a + (p - a) @ d / (d @ d) * d

O = circum(A, B, C)
G = (A + B + C) / 3
H = A + B + C - 2 * O
N = (O + H) / 2
R = np.linalg.norm(A - O)
mids = [(B + C) / 2, (A + C) / 2, (A + B) / 2]
feet = [foot(A, B, C), foot(B, A, C), foot(C, A, B)]
BLUE, ORANGE, VIOLET, GREY = "#3B5BDB", "#E8590C", "#7048E8", "#ADB5BD"

with sx.doc("science-figures-maths-geometry", 420, 345):
    sx.circle(*O, R, fill=None, stroke=GREY, width=0.7)                         # circumcircle
    sx.circle(*N, R / 2, fill="#F3F0FF", stroke=VIOLET, width=1.0)              # nine-point circle, radius R/2
    for p, f in zip((A, B, C), feet):                                           # altitudes, with right angles
        sx.line(*p, *f, color=GREY, width=0.6, dash=[2.5, 1.5])
    for v, side_end, f in zip((A, B, C), (C, C, B), feet):
        sx.angle(f, side_end, v, r=8, right=True, col="#868E96", w=0.6)
    sx.poly([A, B, C], closed=True, fill=None, stroke="#212529", width=1.1)
    d = (H - O) / np.linalg.norm(H - O)
    sx.line(*(O - 40 * d), *(H + 40 * d), color=ORANGE, width=1.1)             # the Euler line
    sx.dots(np.array(mids), 2.2, VIOLET)
    sx.dots(np.array(feet), 2.2, VIOLET)
    for p, name, (dx, dy) in [(O, "$O$", (0, -9)), (G, "$G$", (0, 10)), (H, "$H$", (-9, -8)), (N, "$N$", (-1, -9))]:
        sx.circle(*p, 2.4, fill=ORANGE, stroke="#FFFFFF", width=0.6)
        sx.tex(name, p[0] + dx, p[1] + dy, 9, ORANGE, anchor="center", valign="middle")
    for p, name, (dx, dy) in [(A, "$A$", (-9, 6)), (B, "$B$", (9, 6)), (C, "$C$", (-4, -9))]:
        sx.tex(name, p[0] + dx, p[1] + dy, 10, anchor="center", valign="middle")
    sx.tex(r"$\overrightarrow{OH} = \overrightarrow{OA} + \overrightarrow{OB} + \overrightarrow{OC}, \quad"
           r" OG : GH = 1 : 2, \quad r_N = R/2$", 210, 336, 8, anchor="center")
