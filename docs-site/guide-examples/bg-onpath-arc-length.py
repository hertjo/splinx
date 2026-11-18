import numpy as np
from splinx import draw as sx

# One cubic Bézier drawn twice. Left: nine dots at equal parameter steps t_k = k/8, computed from the Bernstein form;
# they bunch where the curve is slow. Right: nine dots attached to the same curve as Objects on Path, Auto spacing:
# the engine places them at equal arc lengths s_k = kL/8. Under each panel, the speed |B'(t)| over t (left) and the
# arc length s(t) with the dots' parameters (right) are computed from the same control points.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
CTRL = np.array([[40.0, 150.0], [70.0, 20.0], [110.0, 20.0], [270.0, 150.0]])
DX = 320.0
N = 9


def bez(t, C):
    t = np.asarray(t, float)[:, None]
    return (1 - t) ** 3 * C[0] + 3 * (1 - t) ** 2 * t * C[1] + 3 * (1 - t) * t ** 2 * C[2] + t ** 3 * C[3]


def d_of(C):
    return f"M{C[0][0]},{C[0][1]} C{C[1][0]},{C[1][1]} {C[2][0]},{C[2][1]} {C[3][0]},{C[3][1]}"


with sx.doc("bg-onpath-arc-length", 620, 290):
    s = sx.session()
    # (a) equal parameter steps
    sx.poly(bez(np.linspace(0, 1, 200), CTRL), stroke=DIM, width=1.0)
    for p in bez(np.linspace(0, 1, N), CTRL):
        sx.circle(p[0], p[1], 3.6, fill=ORANGE, stroke=None)
    # (b) equal arc lengths, placed by the engine on a real cubic
    right = CTRL + [DX, 0]
    curve = s.queue("path.create", d=d_of(right), appearance=sx._look(fill=None, stroke=DIM, width=1.0))
    sx.markers_along(curve, n=N, shape="dot", size=7.2, color=BLUE)

    # the speed |B'(t)| (left) and the share of the length s(t)/L (right), on the same t axis
    t = np.linspace(0, 1, 400)
    D = 3 * ((1 - t) ** 2)[:, None] * (CTRL[1] - CTRL[0]) + 6 * ((1 - t) * t)[:, None] * (CTRL[2] - CTRL[1]) \
        + 3 * (t ** 2)[:, None] * (CTRL[3] - CTRL[2])
    speed = np.linalg.norm(D, axis=1)
    arc = np.concatenate([[0], np.cumsum((speed[1:] + speed[:-1]) / 2 * np.diff(t))])
    L = arc[-1]
    x0, w, y0, h = 40.0, 230.0, 270.0, 70.0
    sx.line(x0, y0, x0 + w, y0, stroke=INK, width=0.8)
    sx.poly(np.c_[x0 + w * t, y0 - h * speed / speed.max()], stroke=ORANGE, width=1.4)
    sx.tex(r"$|B'(t)|$", x0 + w + 8, y0 - h * speed[-1] / speed.max(), 13, ORANGE, anchor="left", valign="middle")
    xr = x0 + DX
    sx.line(xr, y0, xr + w, y0, stroke=INK, width=0.8)
    sx.poly(np.c_[xr + w * t, y0 - h * arc / L], stroke=BLUE, width=1.4)
    sx.tex(r"$s(t)/L$", xr + w + 8, y0 - h, 13, BLUE, anchor="left", valign="middle")
    # the parameters of the equal-length dots: where s(t) crosses k/8
    for k in range(N):
        tk = np.interp(k / (N - 1), arc / L, t)
        sx.line(xr + w * tk, y0, xr + w * tk, y0 - h * k / (N - 1), stroke=BLUE, width=0.5, dash=[2, 2])
    for x in (x0, xr):
        sx.tex("$0$", x, y0 + 14, 12, DIM, anchor="center")
        sx.tex("$1$", x + w, y0 + 14, 12, DIM, anchor="center")
        sx.tex("$t$", x + w / 2, y0 + 14, 12, DIM, anchor="center")
