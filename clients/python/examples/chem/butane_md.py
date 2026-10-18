"""Butane turning about its central bond: a short molecular dynamics trajectory, gauche ⇌ anti.

n-Butane (C4H10) jiggles at 550 K; every few picoseconds the thermal kicks carry it over the barrier of its central
C–C bond, from anti (the end carbons opposite, φ = 180°) to one of the two gauche forms (φ = ±60°) and back.
Left: the molecule, its first three carbons held still (``align=[0, 1, 2]``) so the fourth is seen swinging round
the bond; right: the model's torsion energy V(φ) with a dot where the molecule is, over the histogram of the angles
visited so far (the populations building up: anti most, the two gauche wells less).

What made the trajectory (computed here, nothing downloaded), honestly:

* a small classical force field, not a quantum or a published production force field: harmonic bonds and angles
  with OPLS-AA's constants (C–C 1.529 Å, C–H 1.090 Å; C–C–C 112.7°, C–C–H 110.7°, H–C–H 107.8°); one effective
  three-term torsion for C–C–C–C, V(φ) = V1/2 (1 + cos φ) + V2/2 (1 − cos 2φ) + V3/2 (1 + cos 3φ), fitted to the
  textbook values gauche 0.9, anti → gauche barrier 3.3 and syn 5.5 kcal/mol (it stands in for the H···H and
  CH3···CH3 contacts, which are not modelled: there are no non-bonded terms); a three-fold 2.9 kcal/mol barrier for
  each methyl group's rotation;
* Langevin dynamics (BAOAB, 0.5 fs steps, friction 1 / ps) at 550 K, hotter than room temperature on purpose: at
  300 K a hop happens about once in 100 ps, at 550 K about once in a few ps. The 9 ps shown are the stretch of a
  36 ps run with the most hops that starts in anti, so they are denser than in an average stretch (and an anti-gauche
  population count over so short a window is only indicative);
* frames saved every 10 fs, then (``smooth=1.5``) a 15 fs Gaussian over frames, which removes the C–H stretches and
  H–C–H bends (periods 11–25 fs, which would flicker at video rate) and keeps the torsions, methyl rotations and
  angle bending; played at a third of a picosecond per second, about 3 × 10¹² times slower than life.

The trajectory is cached as a multi-frame XYZ in the temp folder and read back with ``chem.trajectory``.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/butane_md.py (writes
figs/*.mp4).
"""
import os
import tempfile

import numpy as np

from splinx import chem
from splinx import draw as sx

W, H = 960, 540
BG, INK, SOFT, ACCENT, DEEP = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#5C5AD6"

# ---------------------------------------------------------------- the model
KB, CONV = 0.0019872041, 4.184e-4  # kcal/mol/K; (kcal/mol/Å/amu) → Å/fs²
ELS = ["C"] * 4 + ["H"] * 10       # C0 C1 C2 C3, then H on C0 (4–6), C1 (7, 8), C2 (9, 10), C3 (11–13)
MASS = np.array([12.011 if e == "C" else 1.008 for e in ELS])
HOOK = {0: (4, 5, 6), 1: (7, 8), 2: (9, 10), 3: (11, 12, 13)}
BONDS = [(0, 1), (1, 2), (2, 3)] + [(c, h) for c, hs in HOOK.items() for h in hs]
NBR = [[b for a, b in BONDS if a == i] + [a for a, b in BONDS if b == i] for i in range(14)]
ANGLES = [(i, j, k) for j in range(14) for x, i in enumerate(NBR[j]) for k in NBR[j][x + 1:]]
V1, V2, V3 = 2.067, -0.867, 3.433  # kcal/mol: V(60°) = 0.9, V(120°) = 3.3, V(0°) = 5.5, V(180°) = 0
TORS = [((0, 1, 2, 3), [(1, V1), (2, -V2), (3, V3)])]  # (n, ±V/2·2): V/2 (1 ± cos nφ)
TORS += [((h, 0, 1, 2), [(3, 2.9 / 3)]) for h in HOOK[0]] + [((h, 3, 2, 1), [(3, 2.9 / 3)]) for h in HOOK[3]]

BI = np.array(BONDS)
BK, B0 = np.array([(268.0, 1.529) if ELS[b] == "C" else (340.0, 1.090) for a, b in BONDS]).T
AI = np.array(ANGLES)
AK, A0 = np.array([[(58.35, 112.7), (37.5, 110.7), (33.0, 107.8)][[ELS[i], ELS[k]].count("H")]
                   for i, j, k in ANGLES]).T
A0 = np.radians(A0)
TI = np.array([t[0] for t in TORS])
TN = np.array([[n for n, _ in t[1]] + [0] * (3 - len(t[1])) for t in TORS], float)
TV = np.array([[v for _, v in t[1]] + [0.0] * (3 - len(t[1])) for t in TORS])


def torsion_energy(phi):
    """The C–C–C–C torsion V(φ) (kcal/mol), φ in degrees (180: anti)."""
    p = np.radians(phi)
    return V1 / 2 * (1 + np.cos(p)) + V2 / 2 * (1 - np.cos(2 * p)) + V3 / 2 * (1 + np.cos(3 * p))


def _onto(idx):
    M = np.zeros((14, len(idx)))
    M[idx, np.arange(len(idx))] = 1.0
    return M


SB0, SB1 = _onto(BI[:, 0]), _onto(BI[:, 1])
SA0, SA1, SA2 = (_onto(AI[:, c]) for c in range(3))
ST = [_onto(TI[:, c]) for c in range(4)]


def _cross(a, b):
    out = np.empty_like(a)
    out[:, 0] = a[:, 1] * b[:, 2] - a[:, 2] * b[:, 1]
    out[:, 1] = a[:, 2] * b[:, 0] - a[:, 0] * b[:, 2]
    out[:, 2] = a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
    return out


def forces(P):
    """−∇E (kcal/mol/Å): harmonic bonds k (r − r0)², angles k (θ − θ0)², torsions Σ V/2 (1 ± cos nφ)."""
    d = P[BI[:, 1]] - P[BI[:, 0]]
    r = np.sqrt((d * d).sum(1))
    g = (2 * BK * (r - B0) / r)[:, None] * d
    F = SB0 @ g - SB1 @ g
    u, v = P[AI[:, 0]] - P[AI[:, 1]], P[AI[:, 2]] - P[AI[:, 1]]
    ru, rv = np.sqrt((u * u).sum(1)), np.sqrt((v * v).sum(1))
    c = np.clip((u * v).sum(1) / (ru * rv), -0.999999, 0.999999)
    dE = (2 * AK * (np.arccos(c) - A0) / np.sqrt(1 - c * c))[:, None]
    ruv = (ru * rv)[:, None]
    gu = -(v / ruv - c[:, None] * u / (ru ** 2)[:, None]) * dE
    gv = -(u / ruv - c[:, None] * v / (rv ** 2)[:, None]) * dE
    F += SA1 @ (gu + gv) - SA0 @ gu - SA2 @ gv
    i, j, k, l = TI.T  # noqa: E741
    Fv, G, Hv = P[i] - P[j], P[j] - P[k], P[l] - P[k]
    A, B = _cross(Fv, G), _cross(Hv, G)
    nG = np.sqrt((G * G).sum(1))[:, None]
    phi = np.arctan2((_cross(B, A) * G).sum(1) / nG[:, 0], (A * B).sum(1))
    w = (0.5 * TV * TN * np.sin(TN * phi[:, None])).sum(1)[:, None]  # −dE/dφ
    a_, b_ = A / (A * A).sum(1)[:, None], B / (B * B).sum(1)[:, None]
    FG, HG = (Fv * G).sum(1)[:, None] / nG, (Hv * G).sum(1)[:, None] / nG
    gi, gl = -nG * a_, nG * b_  # dφ/dx (Blondel & Karplus 1996)
    gj = -gi + FG * a_ - HG * b_
    gk = -gl - FG * a_ + HG * b_
    return F + ST[0] @ (w * gi) + ST[1] @ (w * gj) + ST[2] @ (w * gk) + ST[3] @ (w * gl)


def anti_butane():
    """Anti butane, C1–C2 along x, C0 below and C3 above in the xz plane, the hydrogens staggered."""
    P = np.zeros((14, 3))
    a = np.radians(112.7 - 90)
    P[1], P[2] = [-0.7645, 0, 0], [0.7645, 0, 0]
    P[0] = P[1] + 1.529 * np.array([-np.sin(a), 0, -np.cos(a)])
    P[3] = P[2] + 1.529 * np.array([np.sin(a), 0, np.cos(a)])
    for c in (1, 2):  # CH2: the two H either side of the C–C–C plane
        ua, ub = ((P[n] - P[c]) / np.linalg.norm(P[n] - P[c]) for n in (c - 1, c + 1))
        dd, n = -(ua + ub) / np.linalg.norm(ua + ub), np.cross(ua, ub) / np.linalg.norm(np.cross(ua, ub))
        t = np.radians(107.8 / 2)
        P[HOOK[c][0]] = P[c] + 1.09 * (dd * np.cos(t) + n * np.sin(t))
        P[HOOK[c][1]] = P[c] + 1.09 * (dd * np.cos(t) - n * np.sin(t))
    for c, o in ((0, 1), (3, 2)):  # CH3, staggered
        u = (P[o] - P[c]) / np.linalg.norm(P[o] - P[c])
        e1 = np.cross(u, [0, 1, 0])
        e1 /= np.linalg.norm(e1)
        e2 = np.cross(u, e1)
        t = np.radians(110.7)
        for m, h in enumerate(HOOK[c]):
            q = np.radians(120 * m)
            P[h] = P[c] + 1.09 * (u * np.cos(t) + np.sin(t) * (e1 * np.cos(q) + e2 * np.sin(q)))
    return P


def langevin(T=550.0, ps=36.0, dt=0.5, gamma=1.0, every=10.0, equil=2.0, seed=15):
    """BAOAB Langevin dynamics (Leimkuhler & Matthews 2013): frames (F, 14, 3) every ``every`` fs after ``equil``
    ps, ``ps`` ps of them; ``gamma`` 1/ps."""
    rng = np.random.default_rng(seed)
    P = anti_butane()
    for _ in range(300):  # settle into the force field's minimum
        P += 1e-3 * forces(P)
    sig = np.sqrt(KB * T / MASS * CONV)[:, None]
    V = rng.normal(size=P.shape) * sig
    V -= (MASS[:, None] * V).sum(0) / MASS.sum()
    F = forces(P)
    c1 = np.exp(-gamma * 1e-3 * dt)
    c2 = np.sqrt(1 - c1 * c1)
    kick = (CONV / MASS)[:, None] * 0.5 * dt
    nsave, nequil = int(round(every / dt)), int(round(equil * 1000 / dt))
    out = []
    for s in range(nequil + int(round(ps * 1000 / dt))):
        V += kick * F
        P += 0.5 * dt * V
        V = c1 * V + c2 * sig * rng.normal(size=P.shape)
        P += 0.5 * dt * V
        F = forces(P)
        V += kick * F
        if s >= nequil and (s - nequil) % nsave == 0:
            out.append(P.copy())
    return np.array(out)


def dihedral(P, i=0, j=1, k=2, l=3):  # noqa: E741
    """The dihedral angle (degrees, 0–360) of atoms i–j–k–l in P (…, n, 3)."""
    b0, b1, b2 = P[..., j, :] - P[..., i, :], P[..., k, :] - P[..., j, :], P[..., l, :] - P[..., k, :]
    n1, n2 = np.cross(b0, b1), np.cross(b1, b2)
    m = np.cross(n1, b1 / np.linalg.norm(b1, axis=-1, keepdims=True))
    return np.degrees(np.arctan2((m * n2).sum(-1), (n1 * n2).sum(-1))) % 360


def busiest_window(phi, length, lead=150):
    """The start (frame) of the window of ``length`` frames with the most committed hops between the anti and the
    gauche wells, starting in anti at least ``lead`` frames before its first hop."""
    well = np.where(np.abs(phi - 180) < 60, 0, np.where(phi < 180, 1, -1))
    state, hops = well[0], []
    for i in range(1, len(well)):
        if well[i] != state and np.all(well[i:i + 20] == well[i]):
            state = well[i]
            hops.append(i)
    hops = np.array(hops)
    best, start = -1, 0
    for s in range(0, len(phi) - length, 25):
        inside = hops[(hops >= s) & (hops < s + length)]
        if len(inside) and inside[0] - s >= lead and well[s] == 0 and len(inside) > best:
            best, start = len(inside), s
    return start


# ---------------------------------------------------------------- the trajectory (cached as a multi-frame XYZ)
WINDOW = 900   # frames of 10 fs: 9 ps
RATE = 1 / 3   # ps shown per second
path = os.path.join(tempfile.gettempdir(), "splinx-butane-md-550K-s15-w900b.xyz")
if not os.path.exists(path):
    X = langevin()
    s0 = busiest_window(dihedral(X), WINDOW, lead=100)
    X = X[s0:s0 + WINDOW + 1]
    # turned (rigidly) so frame 0 has C1–C2 along x and C0 below it in the xz plane, as anti_butane() is built
    ref = anti_butane()[:3]
    A = X[0, :3] - X[0, :3].mean(0)
    U, _, Vt = np.linalg.svd(A.T @ (ref - ref.mean(0)))
    R = Vt.T @ np.diag([1, 1, np.sign(np.linalg.det(Vt.T @ U.T))]) @ U.T
    X = (X - X[0, :3].mean(0)) @ R.T + ref.mean(0)
    with open(path + ".part", "w") as f:
        for k, P in enumerate(X):
            f.write(f"14\nn-butane, Langevin 550 K, t = {10 * (s0 + k)} fs\n")
            f.write("".join(f"{e} {x:.5f} {y:.5f} {z:.5f}\n" for e, (x, y, z) in zip(ELS, P)))
    os.replace(path + ".part", path)

tr = chem.trajectory(path, align=[0, 1, 2], smooth=1.5)  # C0–C1–C2 held still: C3 swings round the bond
assert len(tr.bonds) == 13
PS = (len(tr) - 1) * 0.01  # ps shown
phis = dihedral(tr.frames)

# ---------------------------------------------------------------- the picture
MOL = (20, 0, 540)                          # the molecule's square
PX0, PX1, PY0, PY1 = 590, 910, 140, 380     # the energy panel: φ 0–360° across, V 0–6 kcal/mol up
VMAX = 6.0
HB = 72                                     # histogram height (pt) under the axis
BINS = 72


def px(phi):
    return PX0 + (PX1 - PX0) * np.asarray(phi) / 360.0


def py(v):
    return PY1 - (PY1 - PY0) * np.asarray(v) / VMAX


def mix(a, b, t):
    ca, cb = (np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float) for c in (a, b))
    return "#%02X%02X%02X" % tuple(np.rint(ca + (cb - ca) * min(max(t, 0.0), 1.0)).astype(int))


grid = np.linspace(0, 360, 241)
curve = np.stack([px(grid), py(torsion_energy(grid))], 1)
camera = lambda u: sx.Camera(-60 + 10 * np.sin(2 * np.pi * u), 18 + 5 * np.sin(2 * np.pi * u + 1.0))  # noqa: E731
tr.place(*MOL, camera=camera, extent=0.8 * tr.extent(0.55), highlight=[0, 3], highlight_color=ACCENT)


def panel(u, a=1.0):
    """The energy profile, the angles visited so far (histogram) and a dot where the molecule is; ``a``: fade."""
    k = u * (len(tr) - 1)
    seen = phis[:int(k) + 1]
    # histogram of the angles visited: the populations
    h, edges = np.histogram(seen, bins=BINS, range=(0, 360))
    if h.max() > 0:
        top = HB * h / max(h.max(), 1)
        bars = [np.array([[px(edges[b]) + 0.6, PY1 + 10], [px(edges[b + 1]) - 0.6, PY1 + 10],
                          [px(edges[b + 1]) - 0.6, PY1 + 10 + top[b]], [px(edges[b]) + 0.6, PY1 + 10 + top[b]]])
                for b in range(BINS) if top[b] > 0.4]
        if bars:
            sx.multi(bars, closed=True, fill=mix(BG, DEEP, 0.75 * a), stroke=None)
    # axis and the curve
    sx.poly(np.array([[PX0, PY1 + 4], [PX1, PY1 + 4]]), stroke=mix(BG, SOFT, 0.45 * a), width=0.7)
    for p in (60, 180, 300):
        sx.poly(np.array([[px(p), PY1 + 4], [px(p), PY1 + 8]]), stroke=mix(BG, SOFT, 0.6 * a), width=0.7)
    sx.poly(curve, stroke=mix(BG, SOFT, a), width=1.6)
    for p, s in ((60, "gauche"), (180, "anti"), (300, "gauche")):
        sx.tex(rf"\textsf{{{s}}}", px(p), PY1 + HB + 30, 11, mix(BG, SOFT, a), anchor="center")
    # where the molecule is now
    phi = float(dihedral(tr.positions(u)))
    x, y = float(px(phi)), float(py(torsion_energy(phi)))
    for r, op in ((11, 0.10), (7, 0.22)):
        sx.circle(x, y, r, fill=mix(BG, ACCENT, op * a), stroke=None)
    sx.circle(x, y, 4.2, fill=mix(BG, ACCENT, a), stroke=None)
    sx.poly(np.array([[x, y + 6], [x, PY1 + 4]]), stroke=mix(BG, ACCENT, 0.35 * a), width=0.8)
    clock(k * 0.01, PX1, PY0 - 34, mix(BG, SOFT, 0.8 * a))


def clock(t, x, y, color):
    """The time shown, "4.2 ps", right-aligned at x glyph by glyph, so each glyph is typeset once (not a new LaTeX
    label every frame)."""
    sx.tex(r"\textsf{ps}", x, y, 10, color, anchor="right")
    r = x - sx.texw(r"\textsf{ps}", 10) - 3.5
    for ch in reversed(f"{t:.1f}"):
        sx.tex(rf"\textsf{{{ch}}}", r, y, 10, color, anchor="right")
        r -= sx.texw(rf"\textsf{{{ch}}}", 10)


def frame(u):
    tr.show(u)
    panel(u)


start = lambda: frame(0.0)  # noqa: E731
sx.background(BG)
sx.play(sx.FadeIn(start), duration=0.8)
sx.remove(start)
sx.play(sx.Animate(frame), duration=PS / RATE, ease="linear")   # a third of a ps per second
sx.wait(0.6)

sx.Anim("butane_md", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
