"""Geodesics on a torus: twelve straightest paths leaving one point on the outer equator in evenly spread directions.
Those that start along the equator stay on it; steeper ones wind round the hole; some bend back towards the outside.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/torus_geodesics.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
Rr, rr = 2.0, 0.8
X = lambda u, v: ((Rr + rr * np.cos(v)) * np.cos(u), (Rr + rr * np.cos(v)) * np.sin(u), rr * np.sin(v))  # noqa: E731
DIRS = np.linspace(0, np.pi, 12, endpoint=False) + 0.13
PATHS = [sm.geodesic(X, (0.0, 0.0), (np.cos(a) / Rr, np.sin(a) / rr), length=16.0, steps=500)[1] for a in DIRS]
uu, vv = np.meshgrid(np.linspace(0, 2 * np.pi, 90), np.linspace(0, 2 * np.pi, 46))
TX, TY, TZ = X(uu, vv)
grow = sx.Value(0.0)
spin = sx.Value(0.0)
COLS = sm.phase_colors(np.linspace(0, 2 * np.pi, len(PATHS), endpoint=False))


def scene():
    S = sx.Scene3D(W, H, camera=sx.orbit(spin(), az0=-35, el=38, zoom=1.0), box=((-3, 3), (-3, 3), (-1.2, 1.2)),
                   aspect=(1, 1, 0.4))
    S.surface(TX, TY, TZ, colors=np.full(TX.shape + (3,), [40, 38, 110], float), shade=0.6)
    S.place("torus")
    n = max(2, int(grow() * len(PATHS[0])))
    S.lines([(p[:n, 0], p[:n, 1], p[:n, 2]) for p in PATHS], col=th.sky, w=1.6)
    for p, col in zip(PATHS, COLS):
        x, y, d = S.proj(*p[n - 1])
        sx.circle(x, y, 2.6, fill=col, stroke=None, glow={"color": col, "size": 6})


def caption():
    sx.tex(r"\text{geodesics on a torus}", 40, 70, 24, th.ink)
    sx.tex(r"$\ddot u^k + \Gamma^k_{ij}\,\dot u^i \dot u^j = 0$", 40, 112, 18, th.lilac)


sx.background(th.bg)
sx.add(scene, caption)
sx.play(grow.to(1.0), spin.to(0.15), duration=10, ease="linear", label="set off")
sx.play(spin.to(0.5), duration=5, ease="smooth", label="look round")
sx.Anim("torus_geodesics", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
