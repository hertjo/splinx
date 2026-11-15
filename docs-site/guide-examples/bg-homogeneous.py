import numpy as np
from splinx import draw as sx

# Homogeneous coordinates in three panels, all computed from 3 x 3 matrices acting on (x, y, w).
# 1. The page is the plane w = 1 above the origin O; each page point (x, y) is the ray from O through (x, y, 1).
# 2. A move by (e, f) is the linear shear  [1 0 e; 0 1 f; 0 0 1]  of space: it keeps O, tilts the w axis and
#    slides the plane w = 1 along itself, so the F moves by (e, f).
# 3. A bottom row (g, 0, 1) instead lifts the plane w = 1 to a tilted plane; sliding each point back along its ray
#    to w = 1 (dividing by w) gives the F in perspective, whose edges along x meet at (1/g, 0).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
BLUE_FILL, ORANGE_FILL, PAPER = "#EEF1FB", "#FDF0E7", "#F6F7FB"
F = np.array([(0, 0), (0.2, 0), (0.2, 0.38), (0.47, 0.38), (0.47, 0.54), (0.2, 0.54), (0.2, 0.74), (0.56, 0.74),
              (0.56, 0.9), (0, 0.9)]) * 1.25 + (0.2, 0.12)
RAYS = [0, 1, 8, 9]                                     # the corners the rays pass through
e, f = 1.0, 0.3
T = np.array([[1, 0, e], [0, 1, f], [0, 0, 1.0]])         # the move, as a shear of space
g = 0.6
P = np.array([[1, 0, 0], [0, 1, 0], [g, 0, 1.0]])         # bottom row (g, 0, 1): a perspective map
X0, X1, Y0, Y1 = -0.25, 2.25, -0.3, 1.45                   # the part of the page shown
F3 = np.array([(x, y, 1.0) for x, y in F])
W, H, TOP = 320, 290, 4


def panel(i):
    S = sx.Scene3D(W, H, az=-108, el=27, box=((X0, X1), (Y0, Y1), (0, 1.65)), aspect=(1.35, 0.85, 0.8),
                   ox=i * W, oy=TOP, margin=6)
    return lambda p: tuple(float(a) for a in S.proj(*p)[:2])


def sheet(Q, w=1.0, **look):
    sx.poly([Q((x, y, w)) for x, y in [(X0, Y0), (X1, Y0), (X1, Y1), (X0, Y1)]], closed=True, **look)


def ray(Q, p, col, w=0.7, dash=None):
    """The segment from O to p, cut at the page w = 1 (what lies above it is drawn after the page)."""
    p = np.asarray(p, float)
    sx.line(Q((0, 0, 0)), Q(p * min(1.0, 1.0 / p[2])), stroke=col, width=w, dash=dash)


def common(Q):
    sx.poly([Q((x, y, 0)) for x, y in [(-0.45, -0.65), (0.9, -0.65), (0.9, 0.9), (-0.45, 0.9)]], closed=True, fill=None,
            stroke="#C9CBD8", width=0.6, dash=[2, 2])                       # part of the floor w = 0
    sx.line(Q((0, 0, 0)), Q((0, 0, 1)), stroke=DIM, width=0.7, dash=[3, 2])  # the w axis


def page(Q):
    sheet(Q, fill=PAPER, stroke=DIM, width=0.7, opacity=90)
    sx.tex(r"$w = 1$", *(np.array(Q((X1, Y0, 1))) + (-46, 20)), 14, DIM)


def origin(Q, label=r"$O$"):
    sx.dot(*Q((0, 0, 0)), 2.6, col=INK)
    sx.tex(label, *(np.array(Q((0, 0, 0))) + (7, 17)), 14, INK)


def at(Q, p, d):
    return np.array(Q(p)) + d


with sx.doc("bg-homogeneous", 3 * W, H + 66):
    # ---- 1: the page lifted to w = 1, each point a ray through the origin
    Q = panel(0)
    common(Q)
    for k in RAYS:
        ray(Q, F3[k], DIM, 0.6, [2, 2])
    page(Q)
    sx.poly([Q(p) for p in F3], closed=True, fill=BLUE_FILL, stroke=BLUE, width=1.3)
    sx.dot(*Q(F3[8]), 2.4, col=BLUE)
    sx.tex(r"$(x, y, 1)$", *at(Q, F3[8], (6, -5)), 14, BLUE)
    origin(Q)
    sx.tex(r"$(x, y) \mapsto (x, y, 1)$", W / 2, H + 26, 14, INK, anchor="center")

    # ---- 2: a move by (e, f) is a shear of space; O stays, the w axis tilts
    Q = panel(1)
    common(Q)
    sx.line(Q((0, 0, 0)), Q(T @ (0, 0, 1)), stroke=ORANGE, width=1.0)
    for k in RAYS:
        ray(Q, F3[k], DIM, 0.6, [2, 2])
        ray(Q, T @ F3[k], ORANGE, 0.7)
    half = np.array([0.5 * (T @ p) for p in F3])          # the level w = 1/2 slides half as far
    sx.poly([Q(p) for p in half], closed=True, fill=None, stroke=ORANGE, width=0.8, dash=[3, 2])
    page(Q)
    sx.poly([Q(p) for p in F3], closed=True, fill=None, stroke=BLUE, width=1.0, dash=[3, 2])
    sx.poly([Q(T @ p) for p in F3], closed=True, fill=ORANGE_FILL, stroke=ORANGE, width=1.3)
    sx.arrow(Q(F3[9]), Q(T @ F3[9]), col=INK, w=0.9, head=4.5)
    sx.tex(r"$(e, f)$", *at(Q, (F3[9] + T @ F3[9]) / 2, (-18, -10)), 14, INK, bg="#FFFFFF")
    origin(Q, r"$O$ stays")
    sx.tex(r"$\begin{pmatrix} 1 & 0 & e \\ 0 & 1 & f \\ 0 & 0 & 1 \end{pmatrix}$", 1.5 * W, H + 2, 14, INK,
           anchor="center", valign="top")

    # ---- 3: bottom row (g, 0, 1): the page tilts; back along the rays to w = 1 gives perspective
    Q = panel(2)
    common(Q)
    lifted = np.array([P @ p for p in F3])                  # (x, y, 1 + g x): on a tilted plane
    proj = lifted / lifted[:, 2:3]                           # divide by w: back to the page
    for k in RAYS:
        ray(Q, lifted[k], ORANGE, 0.7)
    page(Q)
    tilt = [(0, Y0), (1.05, Y0), (1.05, 1.3), (0, 1.3)]     # part of the tilted page; x = 0 stays at w = 1
    sx.poly([Q(P @ (x, y, 1)) for x, y in tilt], closed=True, fill=ORANGE_FILL, stroke=ORANGE, width=0.6,
            opacity=45)
    for k in RAYS:                                           # the rays above the page, up to the tilted plane
        sx.line(Q(proj[k]), Q(lifted[k]), stroke=ORANGE, width=0.7)
    sx.poly([Q(p) for p in lifted], closed=True, fill=None, stroke=ORANGE, width=1.1)
    vp = np.array([1 / g, 0, 1])                             # the image of the direction (1, 0, 0)
    for k in (1, 3, 4, 7, 8):                                # edges along x, extended to the vanishing point
        sx.line(Q(proj[k]), Q(vp), stroke=BLUE, width=0.6, dash=[2, 3])
    sx.poly([Q(p) for p in proj], closed=True, fill=BLUE_FILL, stroke=BLUE, width=1.3)
    sx.dot(*Q(vp), 3, col=BLUE)
    sx.tex(r"$(1/g,\, 0)$", *at(Q, vp, (8, 2)), 14, BLUE, bg="#FFFFFF")
    origin(Q)
    sx.tex(r"$w = 1 + g\,x$", *at(Q, P @ (1.05, 1.3, 1), (6, -4)), 14, ORANGE)
    sx.tex(r"$\begin{pmatrix} 1 & 0 & 0 \\ 0 & 1 & 0 \\ g & 0 & 1 \end{pmatrix}$", 2.5 * W, H + 2, 14, INK,
           anchor="center", valign="top")
