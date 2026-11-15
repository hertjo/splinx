import numpy as np
from splinx import draw as sx

# Projecting a splat. Left, from above: a camera with the default 50 degree vertical field of view on a 2:1 image,
# and three equal round splats (sigma = 0.045 at depth 1) across it; the dashed lines are 1.3 times the field of view,
# where the Jacobian stops growing. Right, the image: each splat's ellipse at 3 sigma, from Sigma' = J W Sigma W^T J^T
# plus 0.3 px^2. Off the axis the same ball is stretched along the line from the centre, by sqrt(1 + (x/z)^2).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
Wpx, Hpx = 300, 150
ty = np.tan(np.radians(25))
tx = ty * Wpx / Hpx
f = (Hpx / 2) / ty
SIG = 0.045
xs = [0.0, 0.42, 0.84]

def cov(x, z=1.0):
    lim = 1.3 * tx
    xc = np.clip(x / z, -lim, lim) * z
    J = np.array([[f / z, 0, -f * xc / z ** 2], [0, f / z, 0]])
    S = J @ (SIG ** 2 * np.eye(3)) @ J.T
    return S + 0.3 * np.eye(2)

def ellipse(cx, cy, C, k=3.0, n=72):
    w, V = np.linalg.eigh(C)
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    pts = (V @ (k * np.sqrt(w)[:, None] * np.stack([np.cos(a), np.sin(a)])))
    return [(cx + p[0], cy + p[1]) for p in pts.T]

with sx.doc("bg-splat-jacobian", 640, 250):
    # from above: camera at the bottom, looking up the page
    E = np.array([158.0, 196.0])
    U = 140.0  # pt per scene unit of depth
    for s in (-1, 1):
        sx.line(E[0], E[1], E[0] + s * tx * 1.1 * U, E[1] - 1.1 * U, stroke=INK, width=1.0)
        sx.line(E[0], E[1], E[0] + s * 1.3 * tx * 0.86 * U, E[1] - 0.86 * U, stroke=DIM, width=0.8, dash=[3, 2])  # lint-ok: the clamp line starts at the eye
    sx.line(E[0] - tx * U, E[1] - U, E[0] + tx * U, E[1] - U, stroke="#C9CCD8", width=0.8)
    for x in xs:
        sx.poly([(E[0] + x * U + SIG * U * np.cos(a), E[1] - U + SIG * U * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 48)],
                closed=True, fill="#FDF0E7", stroke=ORANGE, width=1.2)
    sx.poly([(E[0] - 6, E[1] + 8), (E[0] + 6, E[1] + 8), (E[0], E[1])], closed=True, fill=INK, stroke=None)
    sx.text("from above", E[0], 234, 15, DIM, anchor="center")
    # the image
    x0, y0 = 320, 40
    sx.rect(x0, y0, Wpx, Hpx, fill="#FAFAFC", stroke=INK, width=1.0)
    for x in xs:
        C = cov(x)
        sx.poly(ellipse(x0 + Wpx / 2 + f * x, y0 + Hpx / 2, C), closed=True, fill="#FDF0E7", stroke=ORANGE, width=1.2)  # lint-ok: footprints may run past the frame
        sx.circle(x0 + Wpx / 2 + f * x, y0 + Hpx / 2, 1.8, fill=INK, stroke=None)
    sx.text("on the image", x0 + Wpx / 2, 234, 15, DIM, anchor="center")
