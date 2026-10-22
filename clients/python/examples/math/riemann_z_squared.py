"""z² from the plane onto the Riemann sphere (the complex analysis flagship).

The grid bends under w = z^(1+u) until w = z²: every right-angle mark stays square except the one at 0, where the
angle doubles to 180°. The phase colouring of z² fades in under the grid; the plane tilts into 3D and every point
slides up its projection ray onto the sphere; an orbit shows the colour loop running twice round 0 and twice round
∞. Back on the plane, a contour round the double pole of e^z/z² picks up its residue: I(s) ends at 2πi.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/riemann_z_squared.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-2.4, 2.4), (-1.35, 1.35))   # 100 pt per unit, centred on 0

# 1 · the conformal grid (2D)
G = sm.ConformalGrid(P, domain=(-3.0, -2.1, 3.0, 2.1), marks=[0, 0.5 + 0.5j, -1 + 0.5j, 0.5 - 1j],
                     critical=False)
grid2d = sx.Value(1.0)

# 2 · the plane / sphere painted with z², the grid's lines lifted with it
R = sm.SphereMap(0, 0, W, H, lambda z: z**2, az=-90, el=90, lift=0.0, unit=100, poles=True, opacity=0.0)
lines3d = sx.Value(0.0)
look = G.style()
for kind in ("x_minor", "y_minor", "x", "y", "axes"):
    col, w, op = look[kind]
    R.add_curves(lambda kind=kind: G.lines_data(kind), col, w, lambda op=op: op * lines3d())
rays = sx.Value(0.0)
R.rays([1.6 + 0.9j, -1.8 + 0.6j, 0.4 - 1.1j], opacity=lambda: 40 * rays())

# 3 · the closing integral: e^z / z² on the plane, I(s) in a panel
f = lambda z: np.exp(z) / z**2  # noqa: E731
R2 = sm.RiemannSphere(0, 0, W, H, f=f, az=-90, el=90, lift=0.0, unit=100, grid=False, poles=False, opacity=0.0)
Q = sx.Plot(338, 14, 128, 128, (-3.6, 3.6), (-1.0, 8.0))
C = sm.ContourIntegral(P, f, sm.circle_contour(0, 0.85), panel=Q, poles=[0], readout=(Q.x0, Q.y0 + Q.h + 16))
show_c = sx.Value(0.0)
title = sx.Value(1.0)
title2 = sx.Value(0.0)


def scene():
    if R2.opacity() < 99.5:
        R()
    if grid2d() > 0.01:
        G.opacity = 100 * grid2d()
        G()
    if R2.opacity() > 0.5:
        R2()
    if show_c() > 0.01:
        sx.rect(Q.x0 - 6, Q.y0 - 6, Q.w + 12, Q.h + 34, radius=4, fill=t.bg, stroke=t.ghost, width=0.8)
        C()
    if title() > 0.01:
        sx.tex(r"$w = z^2$", 14, 24, 13, sx.lerp_color(t.bg, t.ink, title()), bg=None)
    if title2() > 0.01:
        sx.tex(r"$\oint e^z/z^2\,dz = 2\pi i$", 14, 24, 13, sx.lerp_color(t.bg, t.ink, title2()))


sx.background(t.bg)
sx.add(scene)
sx.wait(0.8)
sx.play(G.to(lambda z: z**2, path=sm.power_path(2)), duration=3.6)       # the angle at 0 doubles
sx.wait(1.0)
sx.play(R.opacity.to(100.0), grid2d.to(0.75), duration=2.0)              # the phase colouring fades in
sx.play(lines3d.to(0.75), grid2d.to(0.0), duration=0.6)                   # the same lines, now lifted with R
sx.play(R.turn(az=-62, el=26), rays.to(1.0), duration=2.2)                # the plane tilts into 3D
sx.play(sm.LiftToSphere(R), lines3d.to(0.35), duration=3.6)              # up the projection rays
sx.play(rays.set(0.0), duration=0)
sx.wait(0.3)
sx.play(R.turn(az=10, el=-58), duration=3.2)                               # twice round 0 …
sx.wait(0.4)
sx.play(R.turn(az=110, el=62), duration=3.6)                               # … and twice round ∞
sx.wait(0.4)
sx.play(sm.LiftToSphere(R, down=True), R.turn(az=-90, el=90), lines3d.to(0.0), duration=3.0)
sx.play(R2.opacity.to(100.0), title.to(0.0), duration=1.4)                # e^z / z²: the loop twice backwards
sx.play(show_c.set(1.0), duration=0)
sx.play(C.trace(), title2.to(1.0), duration=4.2)                          # I(s) ends at 2πi
sx.wait(1.6)
sx.Anim("riemann_z_squared", W, H, fps=25).mp4(bg=t.bg)   # from the app's Script panel: also its timeline
