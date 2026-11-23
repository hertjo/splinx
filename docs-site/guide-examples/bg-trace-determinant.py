import numpy as np
from splinx import draw as sx
import splinx.math as sm

# The kind of a fixed point is read off the trace and determinant of its Jacobian. Above and below the plane, the
# flow of a linear system for one point of each region, its fixed point marked as sm.phase_portrait marks it.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
BLUE, ORANGE, PLUM = "#3B5BDB", "#E8590C", "#7048E8"
WHITE, STREAM = "#FFFFFF", "#A9B6EE"


def matrix(tr, det, turn=0.45):
    """A 2×2 matrix with this trace and determinant (spirals as rotations, nodes and saddles turned a little)."""
    disc = tr * tr - 4 * det
    if disc < 0:
        a, b = tr / 2, np.sqrt(-disc) / 2
        return np.array([[a, -b], [b, a]])
    l1, l2 = (tr + np.sqrt(disc)) / 2, (tr - np.sqrt(disc)) / 2
    c, s = np.cos(turn), np.sin(turn)
    R = np.array([[c, -s], [s, c]])
    return R @ np.diag([l1, l2]) @ R.T


samples = [(-3.0, 1.2), (-1.4, 2.6), (0.0, 2.6), (1.4, 2.6), (3.0, 1.2)]   # above the tr axis
saddle = (0.0, -1.4)
W, H = 1180, 540
plane = sx.Plot(170, 190, 940, 280, (-4.2, 4.2), (-2.0, 3.6))
TH = 104


def thumb(cx, top, J, start=None):
    sx.rect(cx - TH / 2, top, TH, TH, radius=6, fill=WHITE, stroke=FAINT, width=0.9)
    q = sx.Plot(cx - TH / 2 + 6, top + 6, TH - 12, TH - 12, (-1.0, 1.0), (-1.0, 1.0))
    f = lambda x, y, J=J: (J[0, 0] * x + J[0, 1] * y, J[1, 0] * x + J[1, 1] * y)
    q.streamlines(f, density=0.95, col=STREAM, w=0.7)
    fp = sm.fixed_points(f, ((-1, 1), (-1, 1)), n=5)[0]
    if start is None:   # a saddle: start near its stable direction, so the path comes in and turns away
        start = 0.95 * fp.eigenvectors[:, 0] + 0.04 * fp.eigenvectors[:, 1]
    # one trajectory: forwards into a stable point, backwards out of an unstable one, both ways near a saddle
    g = f if fp.stable or fp.kind == "saddle" else (lambda x, y: tuple(-c for c in f(x, y)))
    path = sm.flow_paths(g, [start], dt=0.01, steps=900)[:, 0]
    if not (fp.stable or fp.kind == "saddle"):
        path = path[::-1]
    from splinx.math.sampling import clip_polyline
    for run in clip_polyline(path, (-1, -1, 1, 1)):
        q.line(run[:, 0], run[:, 1], col=ORANGE, w=1.6)
    sm.fixed_point_mark(float(q.X(0)), float(q.Y(0)), fp, r=3.6, ink=INK, bg=WHITE)
    return fp


with sx.doc("bg-trace-determinant", W, H):
    # a portrait for each region, joined to its point of the plane
    starts = {(-3.0, 1.2): (0.85, 0.75), (-1.4, 2.6): (0.9, 0.6), (0.0, 2.6): (0.55, 0.0), (1.4, 2.6): (0.9, 0.6),
              (3.0, 1.2): (0.85, 0.75)}
    top = 30
    for tr, det in samples:
        cx = float(plane.X(tr))
        fp = thumb(cx, top, matrix(tr, det), starts[(tr, det)])
        sx.text(fp.name, cx, top + TH + 15, 10, INK, anchor="center")
        sx.line(cx, top + TH + 22, cx, float(plane.Y(det)) - 6, stroke=FAINT, width=0.9)
    sy, sx0 = float(plane.Y(saddle[1])), float(plane.X(2.0))
    fp = thumb(sx0, sy - TH / 2, matrix(*saddle))
    sx.text(fp.name, sx0 + TH / 2 + 8, sy + 4, 10, INK)
    sx.line(float(plane.X(saddle[0])) + 6, sy, sx0 - TH / 2 - 6, sy, stroke=FAINT, width=0.9)
    # the plane: axes, the parabola det = tr²/4 where spirals turn into nodes
    sx.line(plane.X(-4.2), plane.Y(0), plane.X(4.2), plane.Y(0), stroke=DIM, width=1.0)
    sx.line(plane.X(0), plane.Y(-2.0), plane.X(0), plane.Y(3.6), stroke=DIM, width=1.0)
    trs = np.linspace(-3.8, 3.8, 200)
    plane.line(trs, trs ** 2 / 4, col=PLUM, w=2.2)
    sx.tex(r"$\operatorname{tr} J$", float(plane.X(4.2)) + 8, float(plane.Y(0)) + 4, 12, DIM)
    sx.tex(r"$\det J$", float(plane.X(0)) + 8, float(plane.Y(3.6)) + 4, 12, DIM)
    sx.text("tr² = 4 det", float(plane.X(3.8)) + 8, float(plane.Y(3.8 ** 2 / 4)) + 4, 10, PLUM)

    for tr, det in samples + [saddle]:
        sx.circle(float(plane.X(tr)), float(plane.Y(det)), 4.6, fill=BLUE, stroke=WHITE, width=1.6)

    # the damped pendulum: its fixed points at θ = 0 (det = 1) and θ = π (det = −1) for damping γ = 0.25, and
    # the path of the first as γ grows from 0 to 3: a spiral until γ = 2, then a node
    gam = np.linspace(0.0, 3.0, 60)
    plane.line(-gam, np.ones_like(gam), col=ORANGE, w=1.6, dash=[4, 3])
    for tr, det, tag, dy in ((-0.25, 1.0, r"$\theta = 0$", -10), (-0.25, -1.0, r"$\theta = \pi$", 4)):
        sx.circle(float(plane.X(tr)), float(plane.Y(det)), 4.2, fill=ORANGE, stroke=WHITE, width=1.6)
        sx.tex(tag, float(plane.X(tr)) - 10, float(plane.Y(det)) + dy, 11, ORANGE, anchor="right")
    x3 = float(plane.X(-3.0))
    sx.circle(x3, float(plane.Y(1.0)), 2.6, fill=ORANGE, stroke=None)
    sx.tex(r"$\gamma = 3$", x3 - 8, float(plane.Y(1.0)) + 16, 11, ORANGE, anchor="center")
    x2 = float(plane.X(-2.0))
    sx.circle(x2, float(plane.Y(1.0)), 4.2, fill=WHITE, stroke=ORANGE, width=1.6)
    sx.tex(r"$\gamma = 2$", x2 + 4, float(plane.Y(1.0)) + 18, 11, ORANGE, anchor="center")
