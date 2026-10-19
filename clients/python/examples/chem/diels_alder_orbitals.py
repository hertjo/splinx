"""Why the Diels–Alder reaction is allowed: the frontier orbitals of cyclopentadiene and maleic anhydride meeting.

The diene's HOMO (ψ2, Hückel: large and of opposite sign on its two end carbons) sits above, the dienophile's LUMO
(the C=C π* mixed with the carbonyls', opposite signs on the two alkene carbons) below; lobes of one sign are blue,
of the other lavender. The two molecules drift together in the endo orientation (the anhydride's C=O groups under
the diene), exactly as ``chem.reaction3d`` brings them together, so at both ends of the forming ring a lobe of the
HOMO meets a lobe of the LUMO of the same colour: the overlap is in phase at both termini at once (shown in the light
of ψ_HOMO · ψ_LUMO > 0 between them), so both new σ bonds can form together — the suprafacial [4 + 2] cycloaddition is
symmetry-allowed. The lobes then fade as the σ bonds grow in and the bridged endo adduct turns.

The orbitals are simple Hückel π orbitals (``chem.huckel``: one 2p per π atom, no overlap, textbook heteroatom
parameters for the anhydride's oxygens), drawn as Slater 2p orbitals combined with the Hückel coefficients — a
qualitative picture, not a calculation. The overall sign of each orbital is a convention: the LUMO's is chosen so the
colours match where they meet (the physics, in phase or not, does not depend on it).

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/diels_alder_orbitals.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.three.iso import Grid, isosurface

W, H = 960, 540
BG, INK, SOFT, ACCENT = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3"

# ---------------------------------------------------------------- the reaction, atom for atom, endo
cpd = chem.molecule("cyclopentadiene")
ma = chem.molecule("maleic anhydride")
endo = chem.molecule(smiles="C1[C@@H]2C=C[C@H]1[C@@H]3[C@H]2C(=O)OC3=O")
rxn = chem.reaction([cpd, ma], [endo])
R3 = chem.reaction3d(rxn, apart=6.5, contact=2.3, twist=30.0, meet=0.5, done=0.8)
mols = [cpd, ma]
groups = [np.flatnonzero(R3.group == r) for r in range(2)]

# ---------------------------------------------------------------- frontier orbitals of each reactant (own coordinates)
homo = chem.huckel(cpd).homo
lumo = chem.huckel(ma).lumo


def fit(r, X):
    """(R, t): reactant r's own coordinates onto its atoms X (n, 3) in the reaction (Kabsch)."""
    A = mols[r].coords[R3.reactant[groups[r]]]
    B = X[groups[r]]
    ca, cb = A.mean(0), B.mean(0)
    U, _, Vt = np.linalg.svd((A - ca).T @ (B - cb))
    d = np.sign(np.linalg.det(Vt.T @ U.T)) or 1.0
    Rm = Vt.T @ np.diag([1.0, 1.0, d]) @ U.T
    return Rm, cb - ca @ Rm.T


def psi(mo, r, X, P):
    """The orbital of reactant r at world points P, its atoms at X."""
    Rm, t = fit(r, X)
    return mo.volume.grid((P - t) @ Rm)


# the forming bonds at contact; the LUMO's overall sign chosen so the lobes meeting there share a colour
contact = R3.positions(R3.meet)
ends = np.array(R3.formed)  # [(diene carbon, dienophile carbon)] in the reaction's numbering
mids = (contact[ends[:, 0]] + contact[ends[:, 1]]) / 2
if np.sum(psi(homo, 0, contact, mids) * psi(lumo, 1, contact, mids)) < 0:
    lumo = lumo.flipped()
lobes = [homo.surface(fraction=0.85), lumo.surface(fraction=0.85)]

# the world, turned so the diene is above the dienophile and the forming bonds lie across the screen
up = -R3.axis
across = contact[ends[1, 1]] - contact[ends[0, 1]]
across -= (across @ up) * up
across /= np.linalg.norm(across)
depth = np.cross(up, across)
rings = contact.mean(0) - mids.mean(0)
if rings @ depth < 0:  # the rings behind the forming bonds, the termini nearest the eye
    across, depth = -across, -depth
TURN = np.stack([across, depth, up])  # world = TURN @ reaction coordinates
CENTER = contact.mean(0) @ TURN.T
PRODUCT = R3.P1.mean(0) @ TURN.T

world = chem.World(background=BG, fog=(1e6, 2e6))
pair = world.add_reaction(R3, period=1.0, fade=1e-6, hold=True, repeat=1, detail="full")
pair.base_turn = TURN
pair.pivot = np.zeros(3)


class Place:
    """Where a reactant is now (turn, at): what its lobes follow."""
    turn, at, scale, pivot, opacity, vis = np.eye(3), np.zeros(3), 1.0, np.zeros(3), 1.0, 1.0


holders = [Place(), Place()]
surf = [world.add_surface(s, follow=h, alpha=0.36, detail="auto") for s, h in zip(lobes, holders)]
glow = world.add_surface(lobes[0], colors=INK, alpha=0.5, bands=2, detail="full", opacity=0.0)  # replaced per frame
glow.pivot = np.zeros(3)

# ψ_HOMO · ψ_LUMO around the forming bonds: where it is positive the lobes overlap in phase
box_lo = contact[ends.ravel()].min(0) - 1.6
box_hi = contact[ends.ravel()].max(0) + 1.6
gx = [np.arange(box_lo[k], box_hi[k] + 1e-9, 0.16) for k in range(3)]
GX, GY, GZ = np.meshgrid(*gx, indexing="ij")
GP = np.c_[GX.ravel(), GY.ravel(), GZ.ravel()]


def overlap(X):
    """The in-phase overlap region with the atoms at X (reaction coordinates), as a Surface (or None)."""
    lo = X[ends.ravel()].mean(0) - contact[ends.ravel()].mean(0)  # the box follows the termini
    P = GP + lo
    f = psi(homo, 0, X, P) * psi(lumo, 1, X, P)
    g = Grid(f.reshape(GX.shape), box_lo + lo, 0.16)
    m = isosurface(g, LEVEL, inside="above", smooth=3)
    if not len(m):
        return None
    from splinx.chem.surfaces import Part, Surface
    c = m.components()
    return Surface([Part(m.subset(c == k), 0) for k in range(int(c.max()) + 1)], None, "overlap", LEVEL)


f0 = psi(homo, 0, contact, GP) * psi(lumo, 1, contact, GP)
LEVEL = 0.3 * float(f0.max())

# ---------------------------------------------------------------- the animation
T_IN, T_MEET, T_HOLD, T_REACT, T_END = 1.2, 7.0, 10.6, 14.0, 17.0
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731


def u_at(t):
    """The reaction's u at time t: the approach (0 → meet), a hold at contact, then the bonds forming (→ 1)."""
    if t < T_IN:
        return 0.0
    if t < T_MEET:
        return R3.meet * smooth((t - T_IN) / (T_MEET - T_IN))
    if t < T_HOLD:
        return R3.meet
    return R3.meet + (1 - R3.meet) * smooth((t - T_HOLD) / (T_REACT - T_HOLD))


def eye_at(t):
    az = -90 + 26 * np.sin(2 * np.pi * (t - T_MEET) / 14.0) * smooth((t - 4.0) / 4.0) + 50 * smooth((t - 13) / 4)
    el = 20 + 8 * smooth((t - T_HOLD) / 2.5) - 4 * smooth((t - 1) / 5)
    scale = 30 + 24 * smooth((t - 1.0) / 6.0) - 6 * smooth((t - T_REACT) / 3)
    k = smooth((t - T_HOLD) / 3.0)  # from the meeting pair to the product's centre
    return chem.Eye(tuple(CENTER * (1 - k) + PRODUCT * k), az, el, scale, None)


def frame(u):
    t = u * T_END
    v = max(u_at(t), 1e-5)
    pair.time(v)
    pair.vis = 1.0
    pair.opacity = smooth(t / 0.8)
    X = R3.positions(v)
    for h, r in zip(holders, range(2)):
        Rm, tt = fit(r, X)
        h.turn, h.at = TURN @ Rm, tt @ TURN.T
    show = smooth(t / 1.0) * (1 - smooth((t - T_HOLD - 0.4) / 1.6))
    for s in surf:
        s.opacity = show
    near = smooth((t - 4.5) / 2.0) * (1 - smooth((t - T_HOLD) / 1.4))
    glow.opacity = 0.0
    if near > 0.01:
        o = overlap(X)
        if o is not None:
            glow.surface = o
            glow.turn, glow.at = TURN, np.zeros(3)
            glow.opacity = near * (0.85 + 0.15 * np.sin(2 * np.pi * t / 1.6))
    world.draw(0, 0, W, H, eye_at(t))


sx.background(BG)
sx.play(sx.Animate(frame), duration=T_END, ease="linear")
sx.wait(0.4)

sx.Anim("diels_alder_orbitals", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
