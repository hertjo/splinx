"""Geodesic distance by the heat method, computed on the Stanford bunny (Crane, Weischedel & Wardetzky 2013). Heat
spreads from one point on the bunny's head for a short time; the direction it flows tells which way distance grows;
one Poisson solve turns those directions into the distance itself. The bands march out over the surface, and a
shortest path runs back down the distance from the tail.

Two sparse solves on 35,000 vertices: native sparse Cholesky (the splinx-cli helper), a fraction of a second.
Run from the app's Script panel to watch it on the timeline, or: python examples/gp/heat_geodesics.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
W, H = 1100, 620
th = sm.math_theme()
V, F = sm.stanford_bunny()
V = V @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T   # the scan is y-up; the scene is z-up
_c = V.mean(0)
_back = (np.abs(V[:, 0] - _c[0]) < 0.06) & (np.abs(V[:, 1] - _c[1]) < 0.06)
SOURCE = int(np.flatnonzero(_back)[np.argmax(V[_back, 2])])         # the middle of the back
TAIL = None                                                        # the path starts at the farthest point


@sx.cached
def compute(V, F, source, tail):
    hm = gp.heat_method(V, F)
    times = hm.t * np.geomspace(0.5, 400, 36)
    heats = []
    for t in times:   # heat after longer and longer times (for the picture; the method needs only the first)
        op = gp.Sparse.diagonal(hm.M) + hm.L * t
        d0 = np.zeros(len(V))
        d0[source] = 1.0
        u = gp.solve(op, d0)
        heats.append(np.log(np.maximum(u / u.max(), 1e-12)))
    d = hm.distance(source)
    far = int(np.argmax(d)) if tail is None else tail
    return np.array(heats, np.float32), d, gp.geodesic_path(V, F, d, far)


HEATS, D, PATH = compute(V, F, SOURCE, TAIL)
DMAX = float(D.max())
NRM = gp._vertex_normals(V, F)
spin, heat, bands, march, path = (sx.Value(0.0) for _ in range(5))


def ramp(x):
    """0 → 1: deep violet, sky, pale (the theme's ramp)."""
    stops = np.array([[38, 30, 110], [90, 70, 220], [30, 170, 243], [200, 240, 255]], float)
    x = np.clip(x, 0, 1) * (len(stops) - 1)
    i = np.minimum(x.astype(int), len(stops) - 2)
    f = (x - i)[:, None]
    return stops[i] * (1 - f) + stops[i + 1] * f


def colours():
    base = np.tile(np.array([201, 198, 255], float), (len(V), 1))
    h = heat()
    if h > 0 and bands() < 1:
        k = min(len(HEATS) - 1, h * (len(HEATS) - 1))
        i = int(k)
        u = HEATS[i] * (1 - (k - i)) + HEATS[min(i + 1, len(HEATS) - 1)] * (k - i)
        c = ramp(np.clip(1 + u / 9.0, 0, 1))
        base = base * (1 - min(1, h * 4)) + c * min(1, h * 4)
    b = bands()
    if b > 0:
        x = D / DMAX
        wave = 0.5 + 0.5 * np.cos(2 * np.pi * (x * 12 - march()))      # bands, alternately light and dark
        c = ramp(0.25 + 0.75 * (1 - x)) * (0.55 + 0.45 * wave[:, None])
        base = base * (1 - b) + c * b
    return base


def bunny():
    S = sx.Scene3D(640, 600, ox=440, oy=10, camera=sx.orbit(spin(), az0=-70, el=14, zoom=1.35), box=((-1, 1),) * 3, aspect=(1, 1, 1),
                   fit="sphere")
    sm.draw_mesh(S, V, F, colors=colours(), material="ceramic", name="bunny", place=False)
    S.place("bunny")
    p = path()
    if p > 0:
        k = max(2, int(len(PATH) * p))
        Q = PATH[:k] + NRM[0] * 0
        S.lines([(Q[:, 0], Q[:, 1], Q[:, 2])], col="#FFB86B", w=4.0)
        S.dots([PATH[0][0]], [PATH[0][1]], [PATH[0][2]], r=6, col="#FFB86B")
    if heat() > 0:
        s0 = V[SOURCE]
        S.dots([s0[0]], [s0[1]], [s0[2]], r=5, col="#FFFFFF")


def text():
    sx.text("geodesic distance: the heat method", 40, 70, 24, th.ink)
    steps = [(heat, r"1.\; $(M + tL)\,u = \delta$", "heat flows from a point for a short time"),
             (bands, r"2.\; $X = -\nabla u / |\nabla u|$", "it flows the way distance grows"),
             (bands, r"3.\; $L\,\phi = -\nabla\!\cdot X$", "the distance: one Poisson solve"),
             (path, r"", "a shortest path runs back down it")]
    for n, (v, tex, words) in enumerate(steps):
        if v() <= 0:
            continue
        y = 150 + 92 * n
        if tex:
            sx.tex(tex, 40, y, 22, th.sky)
        sx.text(words, 40, y + 30, 14, th.soft)
    sx.text("35,000 vertices · two sparse solves", 40, 590, 12, th.soft)


sx.background(th.bg)
sx.add(text, bunny)
sx.play(spin.to(0.15), duration=1.2, label="the bunny")
sx.play(heat.to(1.0), spin.to(0.45), duration=4.0, ease="in_out_sine", label="heat spreads from a point")
sx.play(bands.to(1.0), spin.to(0.6), duration=1.6, label="the distance")
sx.play(march.to(3.0), spin.to(1.1), duration=5.0, ease="linear", label="bands march out")
sx.play(path.to(1.0), march.to(4.2), spin.to(1.35), duration=3.0, ease="in_out_sine", label="a shortest path")
sx.wait(1.5)
sx.Anim("gp_heat_geodesics", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
