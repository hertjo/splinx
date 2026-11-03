"""The whole Stanford bunny flattened onto the plane with every angle kept: conformalized mean curvature flow takes
it to a sphere (conformally), a stereographic projection takes the sphere to the plane (conformally). A checkerboard
drawn on the plane rides back onto the bunny with its squares still square; the price is area (the ears shrink to
small squares, the far side of the sphere swells).

Run from the app's Script panel to watch it on the timeline, or: python examples/gp/conformal_flatten.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
W, H = 1100, 640
th = sm.math_theme()
V0, F0 = sm.stanford_bunny()
V0 = V0 @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T   # the scan is y-up; the scene is z-up
V, F, _ = gp.fill_holes(V0, F0)


@sx.cached
def flatten(V, F):
    snaps = np.array(gp.mean_curvature_flow(V, F, steps=24))
    uv = gp.stereographic(snaps[-1])
    return snaps, uv, gp.angle_distortion(V, F, uv)


SNAPS, UV, DISTORT = flatten(V, F)
SPHERE = SNAPS[-1] - SNAPS[-1].mean(0)
R_S = float(np.linalg.norm(SPHERE, axis=1).mean())
PLANE = np.c_[UV * R_S * 0.55, np.zeros(len(UV))]                   # the flattening, laid in the z = 0 plane
KEEP = np.linalg.norm(UV, axis=1)[F].max(1) < 3.6                     # (the pole's few triangles fly to infinity)
FK = F[KEEP]
CELL = 0.32
ij = np.floor(UV[F].mean(1) / CELL).astype(int)                     # each triangle by the square its centre is in
CHECK = np.repeat(np.where(((ij[:, 0] + ij[:, 1]) % 2 == 0)[:, None], [[236, 233, 255]], [[59, 57, 144]]), 3, 0)
PLAIN = np.tile([201.0, 198, 255], (3 * len(F), 1))
CORNERS = np.arange(3 * len(F)).reshape(-1, 3)                      # every triangle its own corners: crisp squares
NEAR_PLANE = np.repeat(KEEP, 3)
to_sphere, to_plane, paint, back, spin = (sx.Value(0.0) for _ in range(5))


def positions():
    if back() > 0:   # the checkerboard carried back: plane → sphere → bunny
        k = back() * 2
        if k < 1:
            return PLANE * (1 - k) + SPHERE * k
        s = (k - 1) * (len(SNAPS) - 1)
        i = min(int(s), len(SNAPS) - 2)
        f = s - i
        A, B = SNAPS[-1 - i], SNAPS[-2 - i]
        return (A * (1 - f) + B * f) - (A * (1 - f) + B * f).mean(0)
    p = to_plane()
    if p > 0:
        return SPHERE * (1 - p) + PLANE * p
    s = to_sphere() * (len(SNAPS) - 1)
    i = min(int(s), len(SNAPS) - 2)
    f = s - i
    X = SNAPS[i] * (1 - f) + SNAPS[i + 1] * f
    return X - X.mean(0)


def surface():
    tilt = to_plane() if back() <= 0 else max(0.0, 1 - back() * 2)
    el = 14 + (88 - 14) * tilt
    S = sx.Scene3D(640, 620, ox=430, oy=10, camera=sx.orbit(spin(), az0=-70, el=el, zoom=2.0 - 0.75 * tilt),
                   box=((-1.6, 1.6),) * 3, aspect=(1, 1, 1), fit="sphere")
    C = PLAIN * (1 - paint()) + CHECK * paint()
    X = positions()[F].reshape(-1, 3)
    if tilt > 0.5:   # near the plane, the pole's few triangles reach towards infinity: left out
        X, C = X[NEAR_PLANE], C[NEAR_PLANE]
    sm.draw_mesh(S, X, np.arange(len(X)).reshape(-1, 3), colors=C, material="ceramic", name="flat", place=False)
    S.place("flat")


def text():
    sx.text("conformal flattening", 40, 70, 24, th.ink)
    sx.text("bunny → sphere: mean curvature flow, conformalized", 40, 130, 14, th.soft)
    sx.text("sphere → plane: stereographic projection", 40, 154, 14, th.soft)
    sx.text("both keep angles", 40, 178, 14, th.sky)
    if paint() > 0:
        sx.text("a checkerboard on the plane …", 40, 240, 14, th.soft)
    if back() > 0.5:
        sx.text("… rides back with its squares square;", 40, 264, 14, th.soft)
        sx.text("only their sizes change (area isn't kept)", 40, 288, 14, th.soft)
    if to_plane() > 0.99 or back() > 0:
        sx.text(f"median angle error {np.degrees(np.median(DISTORT)):.1f}° over {len(F):,} triangles", 40, 600, 12,
                th.soft)


sx.background(th.bg)
sx.add(text, surface)
sx.play(spin.to(0.1), duration=1.0, label="the bunny")
sx.play(to_sphere.to(1.0), spin.to(0.4), duration=4.0, ease="in_out_sine", label="to the sphere")
sx.play(to_plane.to(1.0), spin.to(0.55), duration=4.0, ease="in_out_sine", label="onto the plane")
sx.play(paint.to(1.0), duration=1.2, label="a checkerboard on the plane")
sx.play(back.to(1.0), spin.to(1.2), duration=7.0, ease="in_out_sine", label="carried back to the bunny")
sx.play(spin.to(1.6), duration=2.5, ease="linear", label="squares stay square")
sx.Anim("gp_conformal_flatten", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
