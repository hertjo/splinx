"""Diels–Alder, then a world where it happens everywhere: cyclopentadiene and maleic anhydride give the endo adduct,
drawn the textbook way (three curly arrows, the transition state, the product). The scheme unfolds into 3D from
exactly the picture on screen and the camera pulls back into a space where the same reaction fires all over, again
and again at staggered times: a diene and a dienophile drift together, turn into the endo orientation (the
anhydride's C=O groups under the diene), the two new σ bonds grow in while the diene's double bonds slide into the
new C=C, and the bridged product tumbles on and fades, to fire again somewhere else (``chem.reaction3d``,
``World.add_reaction``). Copies of the product float between them over a faint floor and a field of tiny atoms. The
camera flies through the crowd, passes close to one pair as it reacts, and settles on the product's cage.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/diels_alder_world_reactions.py
(writes figs/*.mp4).
"""
from dataclasses import replace

import numpy as np

from splinx import chem
from splinx import draw as sx

W, H = 960, 540
BG, INK, SOFT, ACCENT = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3"
r3 = np.sqrt(3) / 2

# ---------------------------------------------------------------- the molecules, drawn by hand (bond lengths, y up)
# cyclopentadiene: the diene's ends C1 (atom 1) and C4 (atom 2) face the dienophile, the CH2 (atom 0) between them
cpd = chem.molecule("cyclopentadiene").with_drawing({1: (0, 1), 3: (-r3, .5), 4: (-r3, -.5), 2: (0, -1), 0: (.5, 0)})
# maleic anhydride: its C=C (atoms 3, 4) upright, the anhydride ring to the right
ma = chem.molecule("maleic anhydride").with_drawing({3: (0, .5), 4: (0, -.5), 5: (.951, .809), 6: (.951, -.809),
                                                      0: (1.539, 0), 1: (1.26, 1.76), 2: (1.26, -1.76)})
# the endo adduct (cis-5-norbornene-endo-2,3-dicarboxylic anhydride): the six-membered ring the reaction closes, the
# CH2 bridge across it and the anhydride fused on; the bridge and the two ring hydrogens point the same way (wedges
# solid or hashed from the conformer's chirality): the anhydride is on the other side, under the new C=C
endo = chem.molecule(smiles="C1[C@@H]2C=C[C@H]1[C@@H]3[C@H]2C(=O)OC3=O")
endo.name = "endo adduct"
endo = endo.with_drawing({3: (0, 1), 8: (-r3, .5), 9: (-r3, -.5), 4: (0, -1), 6: (r3, -.5), 5: (r3, .5), 7: (.42, 0),
                          10: (1.817, .809), 0: (2.405, 0), 11: (1.817, -.809), 1: (2.126, 1.76), 2: (2.126, -1.76),
                          12: (1.15, 1.45), 13: (1.15, -1.45)}, wedges=[(3, 7), (4, 7), (5, 12), (6, 13)])

rxn = chem.reaction([cpd, ma], [endo], above="Δ", name="Diels–Alder").place(60, 76, 840, bond=50, plus=False, ink=INK)
assert sorted(rxn.changes()["formed"]) == [((0, 3), (0, 5)), ((0, 4), (0, 6))]  # C1–C, C4–C: the two σ bonds
d, e = rxn.reactant(0), rxn.reactant(1)
arrows = [chem.curly(e.bond(3, 4), d.atom(1)),       # the dienophile's π bond to C1
          chem.curly(d.bond(1, 3), d.bond(3, 4)),    # C1=C2's π bond into C2–C3: the new C=C
          chem.curly(d.bond(4, 2), e.atom(4))]       # C3=C4's π bond to the far dienophile carbon


def caption(s, y=36, size=13, color=SOFT):
    f = lambda: sx.tex(rf"\textsf{{{s}}}", W / 2, y, size, color, anchor="center")  # noqa: E731
    return f


c0 = caption(r"The Diels--Alder reaction: cyclopentadiene + maleic anhydride", size=15, color=INK)
c1 = caption(r"three curly arrows round the forming ring: a concerted [4+2] cycloaddition")
c2 = caption(r"endo: the anhydride's C=O groups lie under the diene in the transition state")
c3 = caption(r"two new $\sigma$ bonds and a new C=C: the bridged bicyclic endo adduct")
c4 = caption(r"flat on paper, a cage in 3D")

# ---------------------------------------------------------------- the reaction
sx.background(BG)
sx.add(rxn.before)
sx.play(sx.FadeIn(c0), duration=0.6)
sx.wait(0.8)
sx.play(sx.FadeOut(c0), duration=0.3)
sx.play(sx.FadeIn(c1), duration=0.3)
for a in arrows:
    sx.play(a.animate(), duration=0.7)
sx.wait(1.2)
sx.play(*[sx.FadeOut(a) for a in arrows], sx.FadeOut(c1), duration=0.4)
sx.play(sx.FadeIn(c2), duration=0.3)
sx.play(rxn.animate(ts=True), duration=5.5)
sx.play(sx.FadeOut(c2), duration=0.3)
sx.play(sx.FadeIn(c3), duration=0.3)
sx.wait(1.0)

# ---------------------------------------------------------------- into 3D, from exactly that picture
U = rxn.unfold(which="all", size=170, camera=sx.Camera(-90, 55))
sx.play(U, sx.FadeOut(c3), duration=2.8)
# ---------------------------------------------------------------- the world
# the three molecules as the unfolding left them, then the crowd: the reaction itself, firing over and over at
# staggered times all through a wide space (each pair somewhere else every time), and copies of the product between
# them (none in front of the scheme, none close to it), fading in nearest first
world, eye0 = chem.World.from_unfold(U, W, H, background=BG, fog=(12.0, 160.0), haze=0.9, near=4.0)
diene, dienophile, hero = world.items
hc = hero.center()
diene_at, dienophile_at = diene.at.copy(), dienophile.at.copy()
R3 = chem.reaction3d(rxn, apart=7.0, contact=2.3, twist=40.0, meet=0.42, done=0.68)  # atom for atom, endo
PERIOD = 6.5  # s: drift together 2.7 s, react 1.7 s, the product tumbles on 2.1 s

# the pair the camera passes close to, turned so the eye sees the approach side on: the diene above, the
# dienophile coming up from below with its C=O groups under the diene, looking along the forming ring
F = hc + [-25.0, 105.0, 6.0]
eyeF = chem.Eye(tuple(F), -232, 16, 78, 18)
Re, Ue, De = eyeF.axes()
x_ = -R3.axis                                       # dienophile → diene: up on screen
y_ = R3.P1[5] - R3.P1[6]                            # along the dienophile's C–C: towards the eye
y_ = y_ - (y_ @ x_) * x_
y_ /= np.linalg.norm(y_)
src = np.stack([x_, y_, np.cross(x_, y_)])
dst = np.stack([Ue, De, np.cross(Ue, De)])
tilt = chem.turn(Re, -16) @ chem.turn(Ue, 42)       # from above and aside: both forming bonds and the stack show
featured = world.add_reaction(R3, at=F - R3.P1.mean(0), turn=tilt @ dst.T @ src, period=9.0, repeat=1, hold=True,
                              phase=6.6, fade=0.06, detail="full")  # slower: it meets as the eye arrives

# the eye: pulled back into perspective, out wide over the whole space (reactions firing everywhere), through the
# crowd, close past one pair as it reacts, then low past the product's cage (the CH2 bridge on top, the anhydride
# under the new C=C: endo) and settling on it
keys = [
    (0.00, eye0),
    (0.10, chem.Eye((0, 10, 3), -96, 40, 12, 110)),
    (0.24, chem.Eye(tuple(hc + [-18, 40, 6]), -125, 26, 4.6, 230)),
    (0.38, chem.Eye(tuple(hc + [-60, 60, 8]), -175, 14, 9, 70)),
    (0.46, chem.Eye(tuple(F), -222, 18, 40, 26)),
    (0.555, eyeF),
    (0.65, chem.Eye(tuple(hc + [8, 22, 2]), -275, 20, 20, 40)),
    (0.74, chem.Eye(tuple(hc), -305, 14, 62, 13)),
    (0.85, chem.Eye(tuple(hc), -360, 24, 54, 28)),
    (1.00, chem.Eye(tuple(hc), -420, 26, 58, 30)),
]
# where the eye goes (perspective keys): no molecule there, and half the reactions not far from it
path = np.array([e.position() for e in (chem.eye_path(keys, v) for v in np.linspace(0.08, 1, 300))
                 if e.position() is not None])

rng = np.random.default_rng(7)
held = [it.center() for it in world.items[:3]] + [F]
crowd = []


def free(p, gap):
    if p[1] < hc[1] and abs(p[0]) < 50 and p[2] > -12:  # the first view of the scheme stays clear
        return False
    if np.min(np.linalg.norm(path - p, axis=1)) < 16:  # nothing right in front of the eye
        return False
    if min(np.linalg.norm(p - q) for q in held[:3]) < 22 or np.linalg.norm(p - F) < 45:
        return False
    return min(np.linalg.norm(p - q) for q in held) >= gap


def place(gap, near_path=False):
    while True:
        if near_path:  # somewhere the eye passes within 16 – 50 Å
            v = rng.normal(size=3)
            p = path[rng.integers(len(path))] + v / np.linalg.norm(v) * rng.uniform(16, 50)
        else:
            p = hc + [rng.uniform(-150, 150), rng.uniform(-150, 150), rng.uniform(-26, 48)]
        if free(p, gap):
            held.append(p)
            return p


for k in range(64):  # reactions: each fires up to three times, in three places
    every = rng.uniform(7.0, 9.5)
    ps = np.array([place(15.0, near_path=k % 2 == 0) for _ in range(3)])
    it = world.add_reaction(R3, at=ps - R3.P1.mean(0), turn=chem.turn(rng.normal(size=3), rng.uniform(0, 360)),
                            period=PERIOD, every=every, phase=rng.uniform(-PERIOD, every - PERIOD),
                            spin=(rng.normal(size=3), rng.uniform(-16, 16)), drift=rng.normal(size=3) * 0.4)
    crowd.append([it, None, 0.0, 0.0, min(np.linalg.norm(ps[0] - q) for q in held[:3])])
for k in range(56):  # products floating between
    p = place(9.0)
    it = world.add(endo, opacity=0.0)
    it.at = p - it.pivot
    crowd.append([it, rng.normal(size=3), rng.uniform(0, 360), rng.uniform(-14, 14),
                  min(np.linalg.norm(p - q) for q in held[:3])])
for r, k in enumerate(np.argsort([c[4] for c in crowd])):
    crowd[k][4] = 0.8 + 3.0 * r / len(crowd)  # when it fades in (s)
stars = world.stars(700, radius=480, depth=0.45, size=(0.3, 0.9), center=tuple(hc), opacity=0.0)
floor = world.floor(z=hc[2] - 34, extent=190, step=12, center=tuple(hc[:2]), opacity=0.0)

WORLD = 22.0  # s
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731


def mix(a: str, b: str, t: float) -> str:
    ca, cb = (np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float) for c in (a, b))
    return "#%02X%02X%02X" % tuple(np.rint(ca + (cb - ca) * t).astype(int))


def label(eye, s, item, atoms, a, side=None):
    """A part named beside it, with a thin leader (a: its opacity, as a blend into the background)."""
    if a <= 0.01:
        return
    proj = world._projector(0, 0, W, H, eye)
    P = item.positions()
    x, y, _, k, e = proj(P[list(atoms)].mean(0)[None])
    cx, cy, _, _, ec = proj(P.mean(0)[None])
    if min(e[0], ec[0]) < world.near:  # behind the eye or too close: no label
        return
    d = np.array([x[0] - cx[0], y[0] - cy[0]]) if side is None else np.asarray(side, float)
    d /= max(np.linalg.norm(d), 1e-6)
    r = float(np.max(np.hypot(*(np.array(proj(P)[:2]) - [[cx[0]], [cy[0]]]))))
    a0 = np.array([x[0], y[0]]) + d * 0.6 * k[0]
    a1 = np.array([cx[0], cy[0]]) + d * (r + 26)
    sx.poly(np.array([a0, a1]), stroke=mix(BG, SOFT, a), width=0.9)
    sx.tex(rf"\textsf{{{s}}}", a1[0] + 8 * (1 if d[0] >= 0 else -1), a1[1], 13, mix(BG, INK, a),
           anchor="left" if d[0] >= 0 else "right", valign="middle", bg=BG)


def frame(u):
    t = u * WORLD
    eye = chem.eye_path(keys, u)
    hold = smooth((u - 0.40) / 0.05) * (1 - smooth((u - 0.575) / 0.06))  # the reacting pair held centre stage
    eye = replace(eye, target=tuple(np.asarray(eye.target) * (1 - hold) + F * hold))
    for it, ax, a0, rate, start in crowd:
        it.opacity = smooth((t - start) / 2.0)
        if ax is not None:
            it.turn = chem.turn(ax, a0 + rate * t)
    stars.opacity = floor.opacity = smooth((t - 1.0) / 3.0)
    for it, ax, rate, at in ((diene, (1, .3, .2), 9, diene_at), (dienophile, (.2, 1, .4), -8, dienophile_at)):
        it.turn = chem.turn(ax, rate * max(t - 1.0, 0) * smooth((t - 1.0) / 3.0))
        away = it.center() - it.at - hc + at  # the reactants drift off into the crowd, away from the product
        it.at = at + (away / np.linalg.norm(away) + [0, 0, 0.4]) * 1.4 * max(t - 2.0, 0) * smooth((t - 2.0) / 4.0)
    hero.turn = chem.turn((0, 0, 1), 20 * max(t - 12.0, 0) * smooth((t - 12.0) / 4.0))
    featured.opacity = 1 - smooth((u - 0.575) / 0.03)  # the eye flies on past it: it fades rather than looms
    world.draw(0, 0, W, H, eye, t=t)
    fu = featured.u if featured.vis > 0 else 0.0
    close = smooth((u - 0.40) / 0.04) * featured.opacity
    label(eye, r"diene", featured, [7, 8, 9], close * smooth((fu - 0.08) / 0.08) * (1 - smooth((fu - 0.38) / 0.05)),
          side=(-1, -0.25))
    label(eye, r"dienophile: C=O under the diene (endo)", featured, [0, 10, 11],
          close * smooth((fu - 0.08) / 0.08) * (1 - smooth((fu - 0.38) / 0.05)), side=(1, 0.3))
    label(eye, r"two new $\sigma$ bonds", featured, [3, 4, 5, 6],
          close * smooth((fu - 0.46) / 0.06) * (1 - smooth((fu - 0.8) / 0.08)), side=(1, -0.2))
    near = smooth((u - 0.67) / 0.05) * (1 - smooth((u - 0.79) / 0.04))
    label(eye, r"CH$_2$ bridge", hero, [7], near)
    label(eye, r"endo anhydride", hero, [0], near)


sx.remove(U.figure)
sx.play(sx.Animate(frame), duration=WORLD, ease="linear")
sx.wait(0.5)

sx.Anim("diels_alder_world_reactions", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
