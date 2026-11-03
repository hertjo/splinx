"""Globally optimal direction fields (Knöppel, Crane, Pinkall & Schröder 2013), computed on the Stanford bunny. The
smoothest field of directions is the first eigenvector of the connection Laplacian, the Laplacian whose entries
carry each edge's parallel transport. Traced as streamlines, a vector field (n = 1) flows over the bunny; where it
can't be smooth it has singularities, and their indices add up to 2, the Euler characteristic: Poincaré–Hopf, the
hairy ball theorem. Asked for crosses (n = 4: four directions at right angles, a quad mesher's guide), the same
eigenproblem spreads the curvature over more, smaller singularities of index ±1/4, still adding up to 2.

One sparse eigensolve on 35,000 vertices each (native shift-invert Lanczos), the scan lightly smoothed first.
Run from the app's Script panel to watch it on the timeline, or: python examples/gp/direction_fields.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
W, H = 1100, 620
th = sm.math_theme()
V0, F0 = sm.stanford_bunny()
V0 = V0 @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T   # the scan is y-up; the scene is z-up
V, F, _ = gp.fill_holes(V0, F0)
VECTOR, CROSS_A, CROSS_B, POS, NEG = "#1EAAF3", "#7DD3FC", "#B9B4FF", "#FFB86B", "#C084FC"


@sx.cached
def compute(V, F):
    out = []
    for n in (1, 4):
        fld = gp.direction_field(V, F, n, smooth_steps=3)
        faces, index = gp.singularities(fld)
        fams = [gp.streamlines(V, F, fld, count=700 if n == 1 else 420, steps=34, seed=1)]
        if n == 4:   # the crosses' second family: the same field, its next direction first
            fld.vectors = np.roll(fld.vectors, -1, axis=1)
            fams.append(gp.streamlines(V, F, fld, count=420, steps=34, seed=2))
        out.append((fams, V[F[faces]].mean(1), index, fld.energy))
    return out


(VEC_LINES,), VEC_SING, VEC_INDEX, VEC_E = compute(V, F)[0]
CROSS_LINES, CROSS_SING, CROSS_INDEX, CROSS_E = compute(V, F)[1]
NRM = gp._vertex_normals(V, F)
LIFT = 0.004 * np.ptp(V, 0).max()
PHASE = np.random.default_rng(3).random(1000)
spin, vec, flow, sing, cross, csing = (sx.Value(0.0) for _ in range(6))


def lifted(L):
    """A streamline a hair above the surface (so the surface doesn't hide it)."""
    return L + LIFT * NRM[np.argmin(((V[None, ::40] - L[:, None]) ** 2).sum(-1), 1) * 40]


@sx.cached
def lift_all(lines):
    return [lifted(L) for L in lines]


VEC_L = lift_all(VEC_LINES)
CROSS_L = [lift_all(f) for f in CROSS_LINES]


def comets(lines, t, grow, tail=0.35):
    """Each line drawn as a moving piece (its share ``tail``), sliding along it with ``t``, ``grow`` 0 → 1 fading in."""
    out = []
    for k, L in enumerate(lines):
        m = len(L)
        head = ((PHASE[k % len(PHASE)] + t) % 1.0) * (1 + tail)
        a, b = int(max(0, head - tail * grow) * m), int(min(1, head) * m)
        if b - a > 2:
            P = L[a:b]
            out.append((P[:, 0], P[:, 1], P[:, 2]))
    return out


def bunny():
    S = sx.Scene3D(640, 600, ox=440, oy=10, camera=sx.orbit(spin(), az0=-70, el=14, zoom=1.35), box=((-1, 1),) * 3, aspect=(1, 1, 1),
                   fit="sphere")
    shade = np.array([150, 144, 230], float) * (1 - 0.45 * max(vec(), cross()))   # darkened under the lines
    sm.draw_mesh(S, V, F, colors=np.tile(shade, (len(V), 1)), material="ceramic", name="bunny", place=False)
    S.place("bunny")
    v, c = vec() * (1 - cross()), cross()
    if v > 0:
        S.lines([(L[:, 0], L[:, 1], L[:, 2]) for L in VEC_L], col="#2A3F78", w=0.6)
        S.lines(comets(VEC_L, flow(), v), col=VECTOR, w=1.7)
    if c > 0:
        for fam, col in zip(CROSS_L, (CROSS_A, CROSS_B)):
            S.lines(comets(fam, 0.0, c, tail=1.0), col=col, w=1.2)
    for amount, P, idx in ((sing() * (1 - cross()), VEC_SING, VEC_INDEX), (csing(), CROSS_SING, CROSS_INDEX)):
        if amount > 0:
            for sign, col in ((1, POS), (-1, NEG)):
                Q = P[np.sign(idx) == sign] + 0
                if len(Q):
                    S.dots(Q[:, 0], Q[:, 1], Q[:, 2], r=2 + 5 * amount, col=col)


def text():
    sx.text("direction fields: the smoothest one", 40, 70, 24, th.ink)
    rows = []
    if vec() > 0:
        rows.append((r"$A\,z = \lambda\,M z$", "the connection Laplacian: its first eigenvector", th.sky))
    if sing() > 0:
        pos, neg = int((VEC_INDEX > 0).sum()), int((VEC_INDEX < 0).sum())
        rows.append((r"$\sum_i \mathrm{ind}_i = \chi = 2$", f"{pos} of index +1, {neg} of −1: Poincaré–Hopf", POS))
    if cross() > 0:
        rows.append((r"$n = 4$", "crosses: the same eigenproblem, ρ times four", CROSS_B))
    if csing() > 0:
        pos, neg = int((CROSS_INDEX > 0).sum()), int((CROSS_INDEX < 0).sum())
        rows.append((r"$\pm\tfrac14$", f"{pos} of +1/4, {neg} of −1/4: still 2", POS))
    for n, (tex, words, col) in enumerate(rows):
        y = 150 + 92 * n
        sx.tex(tex, 40, y, 22, col)
        sx.text(words, 40, y + (50 if "sum" in tex else 38), 14, th.soft)   # the big Σ sits lower
    sx.text("35,000 vertices · one sparse eigensolve per field", 40, 590, 12, th.soft)


sx.background(th.bg)
sx.add(text, bunny)
sx.play(spin.to(0.12), duration=1.0, label="the bunny")
sx.play(vec.to(1.0), flow.to(0.5), spin.to(0.3), duration=2.5, ease="in_out_sine", label="the smoothest vector field")
sx.play(flow.to(2.2), spin.to(0.75), duration=5.0, ease="linear", label="it flows over the surface")
sx.play(sing.to(1.0), flow.to(3.0), spin.to(0.95), duration=2.0, ease="linear", label="where it can't be smooth: Poincaré–Hopf")
sx.play(cross.to(1.0), spin.to(1.15), duration=2.0, ease="in_out_sine", label="crosses: n = 4")
sx.play(csing.to(1.0), spin.to(1.5), duration=3.5, ease="in_out_sine", label="their singularities: ±1/4")
sx.wait(1.0)
sx.Anim("gp_direction_fields", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
