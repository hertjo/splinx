"""The Riemann sphere. Seen from above the plane carries its grid; the camera
tilts, and every point slides along its projection ray from N onto the sphere, the lines x = c and y = c becoming
circles through ∞. Then a loxodromic Möbius flow: particles spiral out of −1 and into 1.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/riemann_sphere.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
R = sm.RiemannSphere(0, 0, W, H, az=-90, el=90, lift=0.0, unit=100, grid=False)
s = np.tan(np.linspace(-1.55, 1.55, 161))
xs = np.arange(-2.5, 2.51, 0.5)
R.add_curves(lambda: [c + 1j * s for c in xs], t.sky, 0.8, 85)
R.add_curves(lambda: [s + 1j * c for c in xs], t.violet, 0.8, 85)
R.rays([1.5 + 1j, -2 + 0.5j, 0.5 - 1.2j, 2.2 - 0.4j])
flow = sm.MobiusFlow(R, a=-1, b=1, kind="loxodromic", n=180)
show_flow = sx.Value(0.0)


def particles():
    if show_flow() > 0.5:
        flow()


sx.background(t.bg)
sx.add(R, particles)
sx.wait(0.6)
sx.play(R.turn(az=-60, el=24), duration=2.2)
sx.play(sm.LiftToSphere(R), duration=3.5)
sx.wait(0.4)
sx.play(show_flow.set(1.0), duration=0)
sx.play(flow.run(3.2), R.turn(az=20, el=18), duration=6.5, ease="linear")
sx.wait(0.4)
sx.Anim("riemann_sphere", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
