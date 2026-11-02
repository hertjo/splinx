"""Divergence and curl (Discrete Differential Geometry: An Applied Introduction, §4.6, Figure on p. 69), redrawn and
animated. A field with a lot of divergence ("spreading out") and one with a lot of curl ("spinning around"), drawn
as glyphs on a grid as in the book; as it notes, one is just the other turned by 90 degrees. Here every glyph turns
from one to the other, while particles carried by the field show the spreading and the spinning.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/div_curl.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 680
INK, DOT = "#151515", "#3B3FA8"
N, STEP, SIGMA = 21, 21.0, 70.0          # the grid (glyphs per side, spacing) and the field's width (points)
LEFT, RIGHT = np.array([330.0, 350.0]), np.array([870.0, 350.0])

show, flow, turn = (sx.Value(0.0) for _ in range(3))


def field(p, c, theta):
    """The bump field about c, turned by theta (0: divergence, π/2: curl)."""
    d = p - c
    g = np.exp(-(d ** 2).sum(-1) / (2 * SIGMA ** 2))[..., None] * d / SIGMA
    co, si = np.cos(theta), np.sin(theta)
    return np.stack([co * g[..., 0] - si * g[..., 1], si * g[..., 0] + co * g[..., 1]], -1)


GRID = np.stack(np.meshgrid(np.arange(N) - N // 2, np.arange(N) - N // 2), -1).reshape(-1, 2) * STEP


def glyphs(c, theta, alpha):
    """The field as the book draws it: a short arrow per grid point (dots where it's small), all in two paths."""
    P = GRID + c
    F = field(P, c, theta)
    m = np.linalg.norm(F, axis=1)
    big = m >= 0.04
    sx.dots(P[~big], r=0.9, col=INK, opacity=60 * alpha)
    u = F[big] / m[big, None]
    L = 26 * m[big, None]
    a, b = P[big] - u * L / 2, P[big] + u * L / 2
    sx.multi([np.array([p, q]) for p, q in zip(a, b)], stroke=INK, width=1.1, opacity=100 * alpha)
    h = np.minimum(5.0, 2 + 5 * m[big])[:, None]
    n = np.c_[-u[:, 1], u[:, 0]]
    heads = [np.array([q, q - w * k + v * k * 0.45, q - w * k - v * k * 0.45]) for q, w, v, k in zip(b, u, n, h)]
    sx.multi(heads, closed=True, fill=INK, stroke=None, opacity=100 * alpha)


def trajectories(c, theta, n=90, steps=300, dt=0.12, seed=3):
    """Particles carried by the field: their paths, worked out once."""
    rng = np.random.default_rng(seed)
    r = SIGMA * np.sqrt(rng.uniform(0.02, 1.2, n))
    a = rng.uniform(0, 2 * np.pi, n)
    X = c + np.c_[r * np.cos(a), r * np.sin(a)]
    out = [X.copy()]
    for _ in range(steps):   # midpoint steps: round the curl's circles without drifting outwards
        k1 = field(X, c, theta)
        X = X + dt * 40 * field(X + 0.5 * dt * 40 * k1, c, theta)
        out.append(X.copy())
    return np.array(out)


PATHS = {0.0: trajectories(LEFT, 0.0), 1.0: trajectories(RIGHT, np.pi / 2)}
HALF = (N // 2) * STEP + 8


def particles(c, paths, t):
    i = min(int(t * (len(paths) - 1)), len(paths) - 1)
    for p in paths[i]:
        if np.all(np.abs(p - c) < HALF):
            sx.circle(p[0], p[1], 2.6, fill=DOT, stroke=None, opacity=80)


def figure():
    a = show()
    if a <= 0:
        return
    k = turn()
    th = np.pi / 2 * (k * k * (3 - 2 * k))
    glyphs(LEFT, th, min(1, a * 1.5))
    glyphs(RIGHT, np.pi / 2, min(1, a * 1.5))
    f = flow()
    if f > 0 and k <= 0:
        particles(LEFT, PATHS[0.0], f)
        particles(RIGHT, PATHS[1.0], f)


def text():
    sx.text("4.6  Differential Operators", 60, 50, 24, INK)
    y = 610
    k = turn()
    left = r"$\nabla\cdot X$ \;(a lot of divergence)" if k < 0.5 else r"turned $90^\circ$: \;$\nabla\times X$"
    sx.tex(left, LEFT[0], y, 24, INK, anchor="center")
    sx.tex(r"$\nabla\times X$ \;(a lot of curl)", RIGHT[0], y, 24, INK, anchor="center")
    if k > 0.99:
        sx.tex(r"one field is just a 90-degree rotation of the other", 600, 652, 22, DOT, anchor="center")


sx.background("#FFFFFF")
sx.add(figure, text)
sx.play(show.to(1.0), duration=1.2, label="the two fields")
sx.play(flow.to(1.0), duration=6.0, ease="linear", label="spreading out, spinning around")
sx.wait(0.4)
sx.play(turn.to(1.0), duration=3.0, ease="linear", label="each glyph turns 90 degrees")
sx.wait(2.0)
sx.Anim("crane_div_curl", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
