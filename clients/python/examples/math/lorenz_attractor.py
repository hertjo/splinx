"""The Lorenz attractor: three particles start a thousandth apart, follow the same butterfly for a while, then
drift onto different wings: sensitive dependence on initial conditions. The camera orbits slowly; each particle
leaves a glowing trail that fades with age.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/lorenz_attractor.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
starts = np.array([[0.1, 0.0, 20.0], [0.101, 0.0, 20.0], [0.1, 0.001, 20.0]])
path = sm.trajectories("lorenz", starts, dt=0.005, steps=7200)        # (7201, 3, 3)
box = ((-24, 24), (-30, 30), (0, 54))
u = sx.Value(0.0)


def scene():
    S = sx.Scene3D(W - 290, H, camera=sx.orbit(0.3 * u(), az0=-95, el=10, zoom=1.55), box=box, aspect=(1, 1, 1.15),
                   ox=290, res=0.25)
    sm.attractor_trails(S, path, upto=int(u() * (len(path) - 1)), length=900, w=1.6,
                        colors=[t.sky, t.lilac, t.violet])


def equations():
    sx.rect(24, 150, 250, 210, radius=12, fill=t.panel, stroke=None, opacity=90, shadow={"blur": 16, "opacity": 60})
    sx.tex(r"$\dot x = \sigma(y - x)$", 44, 205, 20, t.ink)
    sx.tex(r"$\dot y = x(\rho - z) - y$", 44, 250, 20, t.ink)
    sx.tex(r"$\dot z = xy - \beta z$", 44, 295, 20, t.ink)
    sx.text("three starts, 0.001 apart", 46, 335, 13, t.lilac)


sx.background(t.bg)
sx.add(equations, scene)
sx.play(u.to(1.0), duration=18, ease="linear", label="diverge")
sx.Anim("lorenz_attractor", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
