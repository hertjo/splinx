"""Two thousand particles on the Lorenz attractor. They start in a small ball; within a few turns the ball is
stretched along the butterfly's wings and folded over, until the particles cover the whole attractor. Each leaves a
short trail coloured by its speed (violet slow, white fast), and the camera orbits slowly.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/lorenz_particles.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
box = ((-24, 24), (-30, 30), (0, 54))
u = sx.Value(0.0)
S0 = sx.Scene3D(W - 270, H, box=box, aspect=(1, 1, 1.15), ox=270)
fl = sm.ODEParticles(S0, "lorenz", n=2000, seed=1, spread=0.6, dt=0.01, duration=16.0, trail=0.3, pieces=6, classes=8,
                     dot=1.0, width=0.7)


def scene():
    S = sx.Scene3D(W - 270, H, camera=sx.orbit(0.25 * u(), az0=-95, el=12, zoom=1.35), box=box, aspect=(1, 1, 1.15),
                   ox=270, res=0.25)
    fl.P = S                                  # the same particles, seen by the moving camera
    fl()


def equations():
    sx.tex(r"$\dot x = \sigma(y - x)$", 40, 205, 20, t.ink)
    sx.tex(r"$\dot y = x(\rho - z) - y$", 40, 250, 20, t.ink)
    sx.tex(r"$\dot z = xy - \beta z$", 40, 295, 20, t.ink)
    sx.text("2,000 particles", 42, 340, 13, t.lilac)


sx.background(t.bg)
sx.add(equations, scene)
sx.play(fl.run(16), u.to(1.0), duration=16, ease="linear", label="spread")
sx.Anim("lorenz_particles", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
