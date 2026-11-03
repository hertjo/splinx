"""Geometry processing, all at once, on the Stanford bunny. A cross field (the smoothest one: an eigenvector of the
connection Laplacian) is traced over it, its singularities marked; geodesic distance from a point (the heat method)
paints bands on it. Then the bunny flows into a sphere (conformalized mean curvature flow) and the sphere unrolls onto
the plane (stereographic projection), and everything drawn on it rides along. Both maps keep angles, so the crosses stay
crosses the whole way: on the plane they are an almost square grid, bending only round the singularities. Then all of
it goes back to the bunny.

A sparse eigensolve, two sparse solves for the distance and 24 for the flow, on 35,000 vertices: a few seconds, cached.
Run from the app's Script panel to watch it on the timeline, or: python examples/gp/grand_tour.py (writes figs/*.mp4).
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
CROSS_A, CROSS_B, POS, NEG = "#7DD3FC", "#C9C4FF", "#FFB86B", "#E879F9"


@sx.cached
def compute(V, F):
    snaps = np.array(gp.mean_curvature_flow(V, F, steps=24))
    uv = gp.stereographic(snaps[-1])
    fld = gp.direction_field(V, F, 4, smooth_steps=3)
    faces, index = gp.singularities(fld)
    fams = [gp.streamlines(V, F, fld, count=380, steps=34, seed=1, anchors=True)[1]]
    fld.vectors = np.roll(fld.vectors, -1, axis=1)          # the crosses' second family
    fams.append(gp.streamlines(V, F, fld, count=380, steps=34, seed=2, anchors=True)[1])
    c = V.mean(0)
    back = (np.abs(V[:, 0] - c[0]) < 0.06) & (np.abs(V[:, 1] - c[1]) < 0.06)
    source = int(np.flatnonzero(back)[np.argmax(V[back, 2])])
    return snaps, uv, fams, faces, index, gp.geodesic_distance(V, F, source), source


SNAPS, UV, FAMS, SING, INDEX, DIST, SOURCE = compute(V, F)
SNAPS = SNAPS - SNAPS.mean(1, keepdims=True)
R_S = float(np.linalg.norm(SNAPS[-1], axis=1).mean())
PLANE = np.c_[UV * R_S * 0.55, np.zeros(len(UV))]
KEEP = np.linalg.norm(UV, axis=1)[F].max(1) < 3.6                     # the pole's few triangles fly to infinity
FAR = ~np.r_[KEEP]
SING_PIN = (SING, np.full((len(SING), 3), 1 / 3))
SRC_PIN = (np.array([np.flatnonzero((F == SOURCE).any(1))[0]]), np.array([[1.0, 0, 0]]))
SRC_PIN[1][0] = (F[SRC_PIN[0][0]] == SOURCE).astype(float)
PHASE = np.random.default_rng(3).random(2000)
DMAX = float(DIST.max())
spin, cross, sing, bands, march, stage, tilt = (sx.Value(0.0) for _ in range(7))


def shape():
    """The surface at ``stage``: 0 bunny → 1 sphere → 2 plane → 3 sphere → 4 bunny."""
    s = stage()
    if s >= 2:
        s = 4 - s
    if s > 1:
        return SNAPS[-1] * (2 - s) + PLANE * (s - 1)
    k = s * (len(SNAPS) - 1)
    i = min(int(k), len(SNAPS) - 2)
    return SNAPS[i] * (1 - (k - i)) + SNAPS[i + 1] * (k - i)


def unrolled():
    """Is the sphere opening towards the plane (the pole's triangles then left out)?"""
    return 1.0 < stage() < 3.0


def flatness():
    s = stage()
    return float(np.clip(1 - abs(s - 2), 0, 1))


def colours():
    base = np.tile(np.array([150, 144, 230], float), (len(V), 1)) * (1 - 0.45 * cross())
    b = bands()
    if b > 0:
        x = DIST / DMAX
        wave = 0.5 + 0.5 * np.cos(2 * np.pi * (x * 14 - march()))
        ramp = np.array([46, 38, 120], float) + np.array([60, 110, 150]) * (1 - x)[:, None]
        base = base * (1 - b) + (ramp * (0.35 + 0.85 * wave[:, None])) * b
    return base


def surface():
    t = flatness()
    S = sx.Scene3D(640, 620, ox=440, oy=10, camera=sx.orbit(spin(), az0=-70, el=14 + 74 * t, zoom=2.0 - 0.75 * t),
                   box=((-1.6, 1.6),) * 3, aspect=(1, 1, 1), fit="sphere")
    X = shape()
    Fd = F[KEEP] if unrolled() else F
    sm.draw_mesh(S, X, Fd, colors=colours(), material="ceramic", name="tour", place=False)
    S.place("tour")
    N = gp._vertex_normals(X, F)
    lift = 0.006 * R_S
    c = cross()
    if c > 0:
        for fam, col, off in zip(FAMS, (CROSS_A, CROSS_B), (0, 1000)):
            curves = []
            for k, pin in enumerate(fam):
                m = len(pin[0])
                grow = min(1.0, max(0.0, c * 1.6 - 0.6 * PHASE[k + off]))
                if grow <= 0:
                    continue
                n = max(2, int(m * grow))
                a = (m - n) // 2
                tri, bary = pin[0][a:a + n], pin[1][a:a + n]
                P = gp.on_surface(X, F, (tri, bary)) + lift * gp.on_surface(N, F, (tri, bary))
                ok = ~FAR[tri] if unrolled() else np.ones(len(tri), bool)
                edges = np.flatnonzero(np.diff(np.r_[False, ok, False].astype(np.int8)))
                for s0, s1 in zip(edges[::2], edges[1::2]):
                    if s1 - s0 > 1:
                        curves.append((P[s0:s1, 0], P[s0:s1, 1], P[s0:s1, 2]))
            S.lines(curves, col=col, w=1.15)
    g = sing()
    if g > 0:
        P = gp.on_surface(X, F, SING_PIN) + 2 * lift * gp.on_surface(N, F, SING_PIN)
        ok = KEEP[SING] if unrolled() else np.ones(len(SING), bool)
        for sign, col in ((1, POS), (-1, NEG)):
            Q = P[(np.sign(INDEX) == sign) & ok]
            if len(Q):
                S.dots(Q[:, 0], Q[:, 1], Q[:, 2], r=1.5 + 4.5 * g, col=col)
    if bands() > 0:
        Q = gp.on_surface(X, F, SRC_PIN) + 2 * lift * gp.on_surface(N, F, SRC_PIN)
        S.dots(Q[:, 0], Q[:, 1], Q[:, 2], r=6 * bands(), col="#FFFFFF")


def text():
    sx.text("geometry processing, all at once", 40, 64, 24, th.ink)
    s = stage()
    rows = [(cross, r"$A z = \lambda M z$", "the smoothest cross field: one eigensolve", CROSS_A),
            (sing, r"$\sum_i \mathrm{ind}_i = \chi = 2$",
             f"{int((INDEX > 0).sum())} singularities of +1/4, {int((INDEX < 0).sum())} of −1/4", POS),
            (bands, r"$L\,\phi = -\nabla\!\cdot X$", "geodesic distance: the heat method", "#9FE0FF"),
            (lambda: min(1.0, s * 3), r"$(M_t + hL)\,X' = M_t X$", "conformal flow to a sphere: angles kept", CROSS_B),
            (lambda: min(1.0, max(0.0, (s - 1) * 3)), r"$w = \frac{x + iy}{1 - z}$", "stereographic onto the plane: angles kept",
             CROSS_B)]
    y = 126
    for v, tex, words, col in rows:
        if v() <= 0:
            continue
        sx.tex(tex, 40, y, 21, col)
        sx.text(words, 40, y + (46 if "sum" in tex or "frac" in tex else 34), 14, th.soft)
        y += 92 if "frac" not in tex else 100
    if s > 1.3:
        sx.text("so the crosses stay crosses, all the way", 40, 590, 15, th.sky)
    else:
        sx.text("35,000 vertices · everything drawn on the surface rides along", 40, 590, 12, th.soft)


sx.background(th.bg)
sx.add(text, surface)
sx.play(spin.to(0.12), duration=1.0, label="the bunny")
sx.play(cross.to(1.0), spin.to(0.35), duration=3.0, ease="in_out_sine", label="the smoothest cross field")
sx.play(sing.to(1.0), spin.to(0.55), duration=1.6, label="its singularities")
sx.play(bands.to(1.0), march.to(1.0), spin.to(0.75), duration=2.4, ease="in_out_sine", label="geodesic distance bands")
sx.play(stage.to(1.0), march.to(2.6), spin.to(1.05), duration=4.5, ease="in_out_sine", label="flow to a sphere: all of it rides along")
sx.play(stage.to(2.0), march.to(3.6), spin.to(1.2), duration=4.0, ease="in_out_sine", label="onto the plane: crosses still square")
sx.play(march.to(4.6), spin.to(1.32), duration=2.5, ease="linear", label="the plane")
sx.play(stage.to(4.0), march.to(7.0), spin.to(2.1), duration=7.0, ease="in_out_sine", label="and back to the bunny")
sx.play(spin.to(2.4), march.to(8.0), duration=2.0, ease="linear")
sx.Anim("gp_grand_tour", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
