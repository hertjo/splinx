"""The README's grid of packs: one tile per pack of the Python package, each with a small animation drawn by Splinx,
popping in one by one, and softer tiles (box and art partly transparent) for packs to come.

    python examples/readme_packs.py [out_dir]          (default docs/images; writes readme-packs.webp)

Run from the app's Script panel it plays on the timeline instead. To add a tile, add one entry to TILES: a title,
the module, a function drawing its animation into a box at time t (seconds since the tile appeared), and whether
the pack is still to come.
"""
import math
import multiprocessing as mp
import os
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

from splinx import draw as sx
from splinx.physics.flows import Flow

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(ROOT, "docs", "images")
W, FPS, SCALE, DURATION = 720, 24, 2.0, 10.0
ROW_H = (420 - 2 * 22 - 2 * 12) / 3   # every tile keeps the size of the first three rows
# One family: the navy / violet / lavender palette, and nothing else.
NAVY, VIOLET, DEEP, INDIGO = "#0500B5", "#6B67EE", "#2B1A7D", "#2A22C8"
SKY, CORNFLOWER = "#1EAAF3", "#5D9CEC"
LAV, PERI, PALE, MIST, HAZE, FROST, ICE = "#9A93F5", "#9C9AE8", "#C9C6FF", "#C9C1F5", "#D9D5F3", "#ECE9FF", "#BFDCEA"
BG, TILE, EDGE, TEXT, MUTED = "#08072A", "#13114A", "#2E2A7A", FROST, PERI


# ---------------------------------------------------------------- the tiles' animations
def core(t, x, y, w, h):
    """Drawing: a curve with its handles, edited live, and a LaTeX label."""
    a = np.array([x + 18, y + h - 16])
    b = np.array([x + w - 22, y + 18])
    c1 = a + [40 + 25 * math.cos(1.3 * t), -50 + 15 * math.sin(1.3 * t)]
    c2 = b + [-70 + 20 * math.sin(0.9 * t), 22]
    s = np.linspace(0, 1, 80)[:, None]
    P = (1 - s) ** 3 * a + 3 * (1 - s) ** 2 * s * c1 + 3 * (1 - s) * s ** 2 * c2 + s ** 3 * b
    sx.poly(P, stroke=SKY, width=2.2)
    for p, q in ((a, c1), (b, c2)):
        sx.poly([p, q], stroke=MUTED, width=0.8)
        sx.circle(*q, 3, fill=TILE, stroke=LAV, width=1.2)
        sx.rect(p[0] - 3.5, p[1] - 3.5, 7, 7, fill=PALE, stroke=None)
    sx.tex(r"$\int_0^1 f(x)\,dx$", x + w - 12, y + h - 12, 12, TEXT, anchor="right")


def animation(t, x, y, w, h):
    """A morphing equation, back and forth: each side held, glyphs flying to their places on arcs."""
    hold, move = 1.7, 0.8
    k = t % (2 * (hold + move))
    u = sx.ease("in_out_cubic")(min(1.0, max(0.0, (k - hold) / move)))
    if k > 2 * hold + move:
        u = 1 - sx.ease("in_out_cubic")(min(1.0, (k - 2 * hold - move) / move))
    cx, cy = x + w / 2, y + h / 2 + 6
    parts = {"a": SKY, "b": LAV}
    A = lambda: sx.tex(r"$(a+b)^2$", cx, cy, 20, TEXT, anchor="center", colors=parts)  # noqa: E731
    B = lambda: sx.tex(r"$a^2 + 2ab + b^2$", cx, cy, 20, TEXT, anchor="center", colors=parts)  # noqa: E731
    if u <= 0:
        A()
    elif u >= 1:
        B()
    else:
        sx.morph(A, B, u, arc=70, unmatched="fade")


ROSES, STEP = (5, 7, 4, 5), 99   # the petal numbers the Maurer rose passes through, its step in degrees
CHORDS = 360 // math.gcd(STEP, 360)   # after these the walk is back where it began


def plots(t, x, y, w, h):
    """A Maurer rose on a polar grid: the rose r = sin nθ walked in steps of 99°, its chords drawing themselves over
    the faint rose; then n changes and every chord slides to the next pattern."""
    r = min(w, h) / 2 - 2
    P = sx.Plot(x + w / 2 - r, y + h / 2 - r, 2 * r, 2 * r, (-1.05, 1.05), (-1.05, 1.05))
    P.polar(rings=3, spokes=12, col=EDGE, w=0.6)
    draw_in, hold, move = 2.6, 1.3, 0.9
    k = max(0.0, t - draw_in - hold)
    step = min(int(k // (hold + move)), len(ROSES) - 2)
    s = sx.ease("in_out_cubic")(min(1.0, max(0.0, (k - step * (hold + move)) / move)))
    n0, n1 = ROSES[step], ROSES[step + 1]
    rad = lambda th: (1 - s) * np.sin(n0 * th) + s * np.sin(n1 * th)  # noqa: E731
    th = np.linspace(0, 2 * np.pi, 720)
    P.line(rad(th) * np.cos(th), rad(th) * np.sin(th), sx.lerp_color(TILE, HAZE, 0.4), 0.9, clip=False)
    u = sx.ease("in_out_sine")(min(1.0, t / draw_in))
    if u > 0:
        th = np.radians(STEP * np.arange(int(CHORDS * u) + 1))
        P.line(rad(th) * np.cos(th), rad(th) * np.sin(th), LAV, 0.7, clip=False)
    sx.tex(rf"$r = \sin {n0 if s < 0.5 else n1}\theta$", x + w - 2, y + h - 12, 7.5, MUTED, anchor="right")
    sx.tex(rf"$d = {STEP}^\circ$", x + w - 2, y + h - 2, 7.5, MUTED, anchor="right")


def _ray_box(p, v, box):
    """The stretch of the line p + s v inside the box (x0, y0, x1, y1)."""
    lo, hi = -1e9, 1e9
    for k in range(2):
        if abs(v[k]) < 1e-12:
            continue
        a, b = (box[k] - p[k]) / v[k], (box[k + 2] - p[k]) / v[k]
        lo, hi = max(lo, min(a, b)), min(hi, max(a, b))
    return p + lo * v, p + hi * v


def geometry(t, x, y, w, h):
    """A triangle constructed: its circumcircle and incircle drawn, angle marks and the Euler line through the
    circumcentre, centroid and orthocentre; then a vertex glides along the circle and everything follows."""
    R = h / 2 - 3
    O = np.array([x + w / 2, y + h / 2])
    on = lambda deg: O + R * np.array([math.cos(math.radians(deg)), -math.sin(math.radians(deg))])  # noqa: E731
    glide = 3.8
    c_deg = 115 - 36 * math.sin(2 * math.pi * max(0.0, t - glide) / 6.0)
    A, B, C = on(205), on(340), on(c_deg)
    a, b, c = np.linalg.norm(B - C), np.linalg.norm(C - A), np.linalg.norm(A - B)
    I = (a * A + b * B + c * C) / (a + b + c)
    s = (a + b + c) / 2
    r_in = math.sqrt(max(s * (s - a) * (s - b) * (s - c), 0)) / s
    G, H = (A + B + C) / 3, A + B + C - 2 * O
    stage = lambda a0, a1: sx.ease("smooth")(min(1.0, max(0.0, (t - a0) / (a1 - a0))))  # noqa: E731

    circum = lambda: sx.circle(*O, R, fill=None, stroke=VIOLET, width=1.0)  # noqa: E731
    incirc = lambda: sx.circle(*I, r_in, fill=None, stroke=SKY, width=1.2)  # noqa: E731
    for fn, (a0, a1) in ((circum, (0.9, 2.0)), (incirc, (1.8, 2.7))):
        k = stage(a0, a1)
        if k >= 1:
            fn()
        elif k > 0:
            sx.Create(fn).draw(k)
    k = stage(0.0, 1.1)
    if k >= 1:
        sx.poly([A, B, C], closed=True, fill=CORNFLOWER, stroke=None, opacity=18)
        sx.poly([A, B, C], closed=True, fill=None, stroke=TEXT, width=1.2)
    elif k > 0:
        sx.Create(lambda: sx.poly([A, B, C], closed=True, fill=None, stroke=TEXT, width=1.2)).draw(k)
    k = stage(2.5, 3.1)
    if k > 0:
        for p, q, r in ((A, B, C), (B, C, A), (C, A, B)):
            sx.angle(p, q, r, r=7, col=sx.lerp_color(TILE, MIST, k), w=0.9)
    k = stage(3.0, 3.8)
    if k > 0:
        v = (H - O) / (np.linalg.norm(H - O) + 1e-9)
        p0, p1 = _ray_box(O, v, (x, y, x + w, y + h))
        sx.poly([O + (p0 - O) * k, O + (p1 - O) * k], stroke=PALE, width=0.9, dash=[3, 2], opacity=90)
        for p, col in ((O, VIOLET), (G, PALE), (H, PALE)):
            sx.circle(*p, 1.9 * k, fill=col, stroke=None)
    k = stage(1.8, 2.7)
    if k > 0:
        sx.circle(*I, 1.6 * k, fill=SKY, stroke=None)
    for p in (A, B, C):
        sx.circle(*p, 2.2, fill=TEXT, stroke=None)


def klein(u, v):
    """A Klein bottle (the figure-8 immersion)."""
    R = 1.6
    c = R + np.cos(u / 2) * np.sin(v) - np.sin(u / 2) * np.sin(2 * v)
    return c * np.cos(u), c * np.sin(u), np.sin(u / 2) * np.sin(v) + np.cos(u / 2) * np.sin(2 * v)


U, V = np.meshgrid(np.linspace(0, 2 * np.pi, 72), np.linspace(0, 2 * np.pi, 36))
KX, KY, KZ = klein(U, V)


def three(t, x, y, w, h):
    """A Klein bottle turning."""
    cam = sx.orbit(t / 10.0, az0=-50, el=28, zoom=2.0)
    S = sx.Scene3D(w, h, camera=cam, box=((-3, 3), (-3, 3), (-1.4, 1.4)), aspect=(1, 1, 0.5), fit="sphere", ox=x,
                   oy=y, margin=2, res=2.0)
    S.surface(KX, KY, KZ, colors=None, stops=[(0, DEEP), (0.5, VIOLET), (1, PALE)], zlim=(-1.4, 1.4))
    S.place()


V10 = list(range(8))
E10 = [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4), (4, 5), (4, 6), (5, 7), (6, 7), (2, 5)]
ADJ = {v: sorted({b for a, b in E10 if a == v} | {a for a, b in E10 if b == v}) for v in V10}
WALK = [0]
for _ in range(200):  # a random walk, fixed once so every frame agrees
    WALK.append(ADJ[WALK[-1]][np.random.default_rng(len(WALK) * 7919).integers(len(ADJ[WALK[-1]]))])
WALK_SRC = """v = start
for _ in range(steps):
    v = random.choice(G[v])
    visits[v] += 1"""
DARK_CODE = {"keyword": LAV, "builtin": MIST, "string": ICE, "comment": MUTED, "number": SKY,
             "definition": CORNFLOWER, "call": ICE, "decorator": PERI, "text": HAZE, "lineno": MUTED,
             "panel": "#0D0B33"}


HEAT = 1.5  # visits that warm a vertex about two thirds of the way


def visit_tint(visits):
    """A vertex's colour by how often it was visited (a smooth count): from a dim deep tone through violet to bright
    blue, easing in as 1 - exp(-visits / HEAT), mixed in OKLab."""
    u = 1 - math.exp(-max(0.0, visits) / HEAT)
    if u < 0.5:
        return sx.lerp_color(DEEP, VIOLET, 2 * u)
    return sx.lerp_color(VIOLET, SKY, 2 * u - 1)


def computer_science(t, x, y, w, h):
    """A random walk on a graph that is laid out by forces, then as a circle, and back: the walker hops along
    edges (a fading trail, vertices tinted by how often they were visited) while the code doing it is typed."""
    code_w, hop, start = 96, 0.62, 1.2
    G = sx.Graph(V10, E10, x + 2, y + 2, w - code_w - 8, h - 4, layout="spring", r=5.5, fill=CORNFLOWER,
                 edge_color=PERI, width=1.0, labels=False)
    C = G.relayout("circular")
    u = 0.5 - 0.5 * math.cos(2 * math.pi * t / 5.0)
    M = G.between(C, sx.ease("smooth")(min(1.0, max(0.0, 1.4 * u - 0.2))))
    pos = lambda v: M.pos[v]  # noqa: E731

    # the walk: hop i goes from WALK[i] to WALK[i + 1] during the first part of its slot
    k = max(0.0, t - start) / hop
    i, f = int(k), k - int(k)
    g = sx.ease("in_out_cubic")(min(1.0, f / 0.45)) if t >= start else 0.0
    # visits so far, the one under way counted as it arrives: the colours change smoothly
    visits = np.bincount(WALK[1:i + 1], minlength=len(V10)).astype(float)
    if t >= start:
        visits[WALK[i + 1]] += g

    def trail():  # the last hops, fading, along the edges
        for j in range(max(0, i - 4), i + 1):
            age = (k - j) / 5.0
            if t >= start and age < 1:
                sx.poly([pos(WALK[j]), pos(WALK[j + 1])], stroke=PALE, width=2.2, opacity=95 * (1 - age),
                        cap="round")

    def walker():
        p = (1 - g) * pos(WALK[i]) + g * pos(WALK[i + 1])
        sx.circle(*p, 7.5, fill=FROST, stroke=None, opacity=18)
        sx.circle(*p, 3.4, fill=FROST, stroke=TILE, width=0.8)

    # edges, the trail, the vertices tinted by their visits, the walker on top
    M.draw({v: visit_tint(visits[v]) for v in V10}, over_edges=trail, on_top=walker)

    # the code, typed, then its line running now lit as the walker hops
    size, pad = 5.4, 4
    cx, cy = x + w - _code_box(size, pad)[2], y
    block = lambda: sx.code(WALK_SRC, cx, cy, size, numbers=False, pad=pad, theme=DARK_CODE)  # noqa: E731
    typed = min(1.0, t / 2.6)
    if typed < 1:
        sx.Type(block).draw(typed)
        return
    bw, bh = _code_box(size, pad)[2:]
    sx.rect(cx, cy, bw, bh, radius=pad, fill=DARK_CODE["panel"], stroke=None)
    line, glow = (2, 1 - f / 0.45) if f < 0.45 else (3, 1 - (f - 0.45) / 0.55)
    lead = (bh - 2 * pad) / 4
    sx.rect(cx + 1.5, cy + pad + line * lead - 0.6, bw - 3, lead + 0.6, radius=1.5, fill=LAV, stroke=None,
            opacity=8 + 20 * max(0.0, glow))
    sx.code(WALK_SRC, cx + pad, cy + pad, size, numbers=False, panel=False, theme=DARK_CODE)


def _code_box(size, pad):
    """(0, 0, w, h) of the walk's code block with its panel."""
    _, _, x1, y1 = sx.capture(lambda: sx.code(WALK_SRC, 0, 0, size, numbers=False, pad=pad, theme=DARK_CODE)).bbox()
    return 0, 0, x1, y1


_FLOWS: dict = {}


def physics(t, x, y, w, h):
    """Stream lines of a pendulum's phase plane, and a flow along them."""
    key = (x, y, w, h)
    if key not in _FLOWS:
        P = sx.Plot(x + 4, y + 4, w - 8, h - 8, (-3.2, 3.2), (-2, 2))
        f = lambda X, Y: (Y, -np.sin(X) - 0.2 * Y)  # noqa: E731
        _FLOWS[key] = (P, Flow(P, f, density=1.0, color=SKY, width=1.4, length=0.3, cycles=1.0))
    P, flow = _FLOWS[key]
    flow.prepare()
    sx.multi([L for L, _ in flow._lines], stroke=sx.lerp_color(TILE, PERI, 0.35), width=0.6)
    flow.draw((t / 6.0) % 1.0)


_DA: dict = {}


def _diels_alder(x, y, w, h):
    """The Diels–Alder scheme (cyclopentadiene + maleic anhydride → the endo adduct) drawn in the box, its unfolding
    into 3D in the palette's element colours, and the same molecules as a world (with the diene's HOMO and the
    dienophile's LUMO as lobes on them, and the two σ bonds the reaction forms): made once per box."""
    from splinx import chem
    from splinx.chem.surfaces import Part, Surface
    from splinx.three.iso import Mesh
    key = (x, y, w, h)
    if key not in _DA:
        r3 = math.sqrt(3) / 2
        cpd = chem.molecule("cyclopentadiene").with_drawing({1: (0, 1), 3: (-r3, .5), 4: (-r3, -.5), 2: (0, -1),
                                                              0: (.5, 0)})
        ma = chem.molecule("maleic anhydride").with_drawing({3: (0, .5), 4: (0, -.5), 5: (.951, .809),
                                                              6: (.951, -.809), 0: (1.539, 0), 1: (1.26, 1.76),
                                                              2: (1.26, -1.76)})
        endo = chem.molecule(smiles="C1[C@@H]2C=C[C@H]1[C@@H]3[C@H]2C(=O)OC3=O").with_drawing(
            {3: (0, 1), 8: (-r3, .5), 9: (-r3, -.5), 4: (0, -1), 6: (r3, -.5), 5: (r3, .5), 7: (.42, 0),
             10: (1.817, .809), 0: (2.405, 0), 11: (1.817, -.809), 1: (2.126, 1.76), 2: (2.126, -1.76),
             12: (1.15, 1.45), 13: (1.15, -1.45)}, wedges=[(3, 7), (4, 7), (5, 12), (6, 13)])
        rxn = chem.reaction([cpd, ma], [endo]).place(x + 14, y, w - 28, h, plus=False, ink=TEXT)
        U = rxn.unfold(which="all", keep_scheme=True, size=0.8 * h, camera=sx.Camera(-90, 40), color="palette")
        world, eye = chem.World.from_unfold(U, w, h, x, y, background=TILE, fog=(1e6, 2e6))
        lobes = []
        for item, mo in zip(world.items[:2], (chem.huckel(cpd).homo, chem.huckel(ma).lumo)):
            S = mo.surface(fraction=0.8)
            A, B = S.molecule.coords, item.coords   # the molecule's own frame onto the world item's (rigid)
            ca, cb = A.mean(0), B.mean(0)
            u_, _, vt = np.linalg.svd((A - ca).T @ (B - cb))
            d = np.sign(np.linalg.det(vt.T @ u_.T)) or 1.0
            R = vt.T @ np.diag([1.0, 1.0, d]) @ u_.T
            parts = [Part(Mesh((q.mesh.V - ca) @ R.T + cb, q.mesh.F, q.mesh.N @ R.T), q.sign) for q in S.parts]
            lobes.append(world.add_surface(Surface(parts, None, "orbital"), follow=item, alpha=0.55, bands=2,
                                           opacity=0.0, detail="full"))
        _DA[key] = (rxn, U, world, eye, lobes)
    return _DA[key]


def chemistry(t, x, y, w, h):
    """The Diels–Alder reaction drawn as a scheme, unfolding into 3D where it is drawn (palette element colours; the
    adduct a bridged cage); the frontier orbitals, the diene's HOMO and the dienophile's LUMO, bloom on the
    reactants and the two new σ bonds light up in the adduct, while every molecule rocks gently in place."""
    from splinx import chem
    rxn, U, world, eye, lobes = _diels_alder(x, y, w, h)
    hold, unfold = 1.0, 2.2
    v = sx.ease("in_out_cubic")(min(1.0, max(0.0, (t - hold) / unfold)))
    if v <= 0:
        rxn.after()
        return
    if v < 1:
        U.frame(v)
        return
    smooth = sx.ease("smooth")
    ramp = lambda a, b: smooth(min(1.0, max(0.0, (t - a) / (b - a))))  # noqa: E731
    t0 = hold + unfold
    right, up, _ = eye.axes
    ang = 26 * ramp(t0, t0 + 1.2) * math.sin(max(0.0, t - t0) / 1.25)
    tilt = -15 * ramp(t0, t0 + 1.4)   # a little edge-on: the lobes above and below the rings
    for it in world.items:
        it.turn = chem.turn(tuple(right), tilt) @ chem.turn(tuple(up), ang)
    on = ramp(t0 + 0.2, t0 + 1.0) * (1 - ramp(t0 + 2.6, t0 + 3.4))
    for s in lobes:
        s.opacity = on
    world.draw(x, y, w, h, eye)
    rxn.scheme.paint_arrow("->")
    lit = ramp(t0 + 2.4, t0 + 2.9)   # the two new σ bonds: a flash as the lobes go, then a steady light
    flash = lit * (1 - ramp(t0 + 2.9, t0 + 4.0))
    if lit > 0.01:
        P = world.items[2].positions()
        for a, b in ((3, 5), (4, 6)):   # the adduct's new bonds (chem.reaction3d(rxn).formed)
            (xa, ya, _), (xb, yb, _) = eye.project(P[a], x, y, w, h), eye.project(P[b], x, y, w, h)
            sx.poly([(xa, ya), (xb, yb)], stroke=SKY, width=3.5 + 5 * flash, opacity=20 * lit + 30 * flash,
                    cap="round")
            sx.poly([(xa, ya), (xb, yb)], stroke=sx.lerp_color(SKY, FROST, 0.5 * flash), width=1.7,
                    opacity=90 * lit, cap="round")


_HIV: dict = {}
HIV_B, DRUG_SCALE = "#5C5AD6", 2.0   # chain B's blue (chain A sky); the drug's ball size


def _protease():
    """HIV-1 protease with indinavir (PDB 1HSG) in a world: the dimer's cartoon, one chain in each of two blues, the
    drug in ball and stick in the palette's element colours; and the turn putting the dimer's two-fold axis upright,
    the flaps over the drug on top. Made once."""
    from splinx import chem
    if not _HIV:
        p = chem.protein(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tests", "data",
                                      "1hsg.cif.gz"))
        world = chem.World(background=TILE, fog=(1e6, 2e6))
        A, B = (np.flatnonzero(p.res_chain == c) for c in ("A", "B"))
        fold = world.add(p, color=lambda k: SKY if p.res_chain[k] == "A" else HIV_B, ligands=[p.ligands[0]],
                         atom_color="palette")
        from splinx.chem.render import _Geom
        from splinx.chem.structures import PALETTE_ELEMENTS
        for it in fold.ligand_items:   # the drug's balls a little bigger: it reads at tile size
            it.G = _Geom(it.molecule, None, "ball-and-stick", DRUG_SCALE, PALETTE_ELEMENTS, None)
        # the two-fold axis: the rotation taking chain A onto chain B turns 180° about it
        X, Y = p.ca[A], p.ca[B]
        u_, _, vt = np.linalg.svd((X - X.mean(0)).T @ (Y - Y.mean(0)))
        d = np.sign(np.linalg.det(vt.T @ u_.T)) or 1.0
        R = vt.T @ np.diag([1.0, 1.0, d]) @ u_.T
        w_, v_ = np.linalg.eig(R)
        axis = np.real(v_[:, np.argmin(abs(w_ - 1))])
        flaps = p.ca[(p.res_num >= 45) & (p.res_num <= 55)].mean(0) - p.ca.mean(0)
        axis *= np.sign(axis @ flaps) or 1.0
        side = np.cross(axis, [1.0, 0.0, 0.0] if abs(axis[0]) < 0.9 else [0.0, 1.0, 0.0])
        side /= np.linalg.norm(side)
        up0 = np.stack([side, np.cross(axis, side), axis])   # rows: the protein's axes onto x, y, z
        _HIV.update(p=p, world=world, fold=fold, up=up0)
    return _HIV


def proteins(t, x, y, w, h):
    """HIV-1 protease (PDB 1HSG), a dimer of two chains in two blues, its cartoon growing from N to C, then turning
    slowly about its two-fold axis with the drug indinavir held in the pocket between the flaps."""
    from splinx import chem
    H_ = _protease()
    p, world, fold = H_["p"], H_["world"], H_["fold"]
    smooth = sx.ease("smooth")
    ramp = lambda a, b: smooth(min(1.0, max(0.0, (t - a) / (b - a))))  # noqa: E731
    g = ramp(0.1, 2.6)
    fold.upto = -0.5 if g <= 0 else (None if g >= 1 else -0.5 + g * len(p))
    for it in fold.ligand_items:
        it.opacity = ramp(2.2, 3.0)
    spin = 110.0 + 13.0 * t   # about the classic view (flaps up, chains side by side) at the middle
    fold.turn = chem.turn((0, 0, 1), spin) @ H_["up"]
    c = fold.pivot
    R = float(np.max(np.linalg.norm(p.ca - c, axis=1)))
    world.draw(x, y, w, h, chem.Eye(tuple(c), -90, 14, h / (2 * R) * 1.5))


_TR: dict = {}


def _transport_data():
    """The transport tile's data, computed once: N points of the word "Splinx" and N points of the Splinx logo (the
    sphinx of the app icon, sampled where it is drawn, with its colours), matched by the exact optimal plan."""
    if not _TR:
        import splinx.math.prob as sp
        icon = Image.open(os.path.join(ROOT, "assets", "app-icon", "splinx-1024.png")).convert("RGB").resize((256, 256))
        a = np.asarray(icon, float) / 255
        bg = a[8, 128]                                   # the icon's ground, just inside its rounded square
        ink = np.linalg.norm(a - bg, axis=2)
        yy, xx = np.mgrid[0:256, 0:256]
        inside = (xx > 14) & (xx < 242) & (yy > 14) & (yy < 242)
        lum = a @ [0.3, 0.5, 0.2]
        edge = np.hypot(np.diff(lum, axis=0, append=lum[-1:]), np.diff(lum, axis=1, append=lum[:, -1:]))
        on = inside & (ink > 0.22)
        w = np.where(on, ink + 6 * np.minimum(edge, 0.12), 0).ravel()   # the contours carry the shape: weigh them up
        rng = np.random.default_rng(11)
        n = 1500
        pick = rng.choice(w.size, n, replace=False, p=w / w.sum())
        py, px = np.divmod(pick, 256)
        jit = rng.uniform(-0.5, 0.5, (n, 2))
        logo = np.c_[(px + jit[:, 0] - 128) / 92, (128 - py - jit[:, 1]) / 92]  # about ±1.3 wide, y up
        cols = a[py, px]
        # 7 colour groups of the logo's blues (a few k-means steps), drawn as one path each
        cent = cols[rng.choice(n, 7, replace=False)]
        for _ in range(12):
            g = np.argmin(((cols[:, None] - cent[None]) ** 2).sum(2), 1)
            cent = np.array([cols[g == k].mean(0) if (g == k).any() else cent[k] for k in range(7)])
        hexes = ["#%02x%02x%02x" % tuple((np.clip(c, 0, 1) * 255).astype(int)) for c in cent]
        # the word "Splinx" in the app's own typeface (Source Sans 3, bundled), sampled the same way
        from PIL import ImageDraw, ImageFont
        font = ImageFont.truetype(os.path.join(ROOT, "assets", "fonts", "SourceSans3-Bold.ttf"), 200)
        word = Image.new("L", (900, 300), 0)
        ImageDraw.Draw(word).text((450, 150), "Splinx", font=font, fill=255, anchor="mm")
        v = np.asarray(word, float) / 255
        ve = np.hypot(np.diff(v, axis=0, append=v[-1:]), np.diff(v, axis=1, append=v[:, -1:]))
        wv = (v + 1.5 * np.minimum(ve, 0.5)).ravel()
        pick = rng.choice(wv.size, n, replace=False, p=wv / wv.sum())
        qy, qx = np.divmod(pick, 900)
        jit = rng.uniform(-0.5, 0.5, (n, 2))
        word = np.c_[(qx + jit[:, 0] - 450) / 200, (150 - qy - jit[:, 1]) / 200]  # about ±1.9 wide
        plan = sp.ot_exact(word, logo)
        i, j, _ = plan.support()
        o = np.argsort(i)
        _TR.update(word=word[i[o]], logo=logo[j[o]], group=g[j[o]], colors=hexes)
    return _TR


def transport(t, x, y, w, h):
    """Transport: the word "Splinx" flows along the exact optimal plan into the Splinx sphinx, each particle taking
    the logo's colour where it lands, holds, and flows back into the word (straight McCann paths)."""
    import splinx.math.prob as sp
    d = _transport_data()
    P = sx.Plot(x, y, w, h, (-1.4 * w / h, 1.4 * w / h), (-1.4, 1.4))
    smooth = sx.ease("in_out_cubic")
    k = t % 7.4  # the whole story fits the time a tile is on screen
    if k < 1.0:      # the word
        u = 0.0
    elif k < 3.4:    # into the sphinx
        u = smooth((k - 1.0) / 2.4)
    elif k < 5.2:    # the sphinx
        u = 1.0
    else:            # back into the word
        u = 1.0 - smooth((k - 5.2) / 2.2)
    Z = (1 - u) * d["word"] + u * d["logo"]
    cols = [sx.lerp_color(SKY, c, u) for c in d["colors"]]
    sp.particles(P, Z, r=0.85 + 0.2 * u, groups=d["group"], colors=cols)


# ---------------------------------------------------------------- the grid
# (title, module, animation(t, x, y, w, h), still to come)
TILES = [
    ("Core", "splinx.draw", core, False),
    ("Animation", "splinx.anim", animation, False),
    ("Plots", "splinx.plot", plots, False),
    ("Geometry", "splinx.geo", geometry, False),
    ("3D", "splinx.three", three, False),
    ("Computer science", "splinx.cs", computer_science, False),
    ("Physics", "splinx.physics", physics, False),
    ("Chemistry", "splinx.chem", chemistry, False),
    ("Protein structures", "splinx.chem", proteins, False),
    ("Transport", "splinx.math.prob", transport, False),
]
COLS, MARGIN, GAP, TITLE_H = 3, 22, 12, 30
H = round(2 * MARGIN + math.ceil(len(TILES) / COLS) * (ROW_H + GAP) - GAP)
POP, STAGGER, START = 0.45, 0.22, 0.2


def boxes():
    """The tiles row by row; a last row that isn't full is centred."""
    tw = (W - 2 * MARGIN - (COLS - 1) * GAP) / COLS
    out = []
    for i in range(len(TILES)):
        row, col = divmod(i, COLS)
        in_row = min(COLS, len(TILES) - row * COLS)
        x0 = MARGIN + (COLS - in_row) * (tw + GAP) / 2
        out.append((x0 + col * (tw + GAP), MARGIN + row * (ROW_H + GAP), tw, ROW_H))
    return out


def frame_of(i, box, soon):
    """A tile's box and labels; packs still to come are softer: their box, border and labels fade into the
    background."""
    x, y, w, h = box
    title, module, _, _ = TILES[i]
    soft = (lambda c, k: sx.lerp_color(BG, c, k)) if soon else (lambda c, k: c)  # noqa: E731
    sx.rect(x, y, w, h, radius=12, fill=soft(TILE, 0.55), stroke=soft(EDGE, 0.8), width=1,
            dash=[4, 3] if soon else None)
    sx.tex(rf"\textsf{{\textbf{{{title}}}}}", x + 14, y + h - 12, 11, soft(MUTED, 0.75) if soon else TEXT)
    sx.tex(rf"\texttt{{{module}}}", x + w - 14, y + h - 12, 8, soft(MUTED, 0.65), anchor="right")


def scene(t):
    T = t * DURATION
    sx.rect(0, 0, W, H, fill=BG, stroke=None)
    for i, box in enumerate(boxes()):
        title, module, draw, soon = TILES[i]
        k = (T - START - i * STAGGER) / POP
        if k <= 0:
            continue
        x, y, w, h = box
        if k < 1:
            grow = sx.ease("out_back")(k)
            c = (x + w / 2, y + h / 2)
            sx.capture(lambda: frame_of(i, box, soon)).transformed(
                [[grow, 0, c[0] * (1 - grow)], [0, grow, c[1] * (1 - grow)]])()
            continue
        frame_of(i, box, soon)
        art = (x + 8, y + 8, w - 16, h - TITLE_H - 10)
        draw(T - START - i * STAGGER - POP, *art)


ANIM = sx.Anim("readme-packs", W, H, scene, duration=DURATION, fps=FPS)


def _render(ks):
    n, folder = _JOB
    sx._S = None
    s = sx.session()
    try:
        for k in ks:
            r = s.ex("file.new", name=f"f{k}", width=W, height=H, units="Points", backgroundContents="white")
            sx._check.begin(W, H)
            scene(ANIM.t(k, n))
            s.flush()
            s.call("ui.render", {"path": os.path.join(folder, f"f-{k:05d}.png"), "scale": SCALE})
            s.ex("file.close", index=r["index"])
    finally:
        s.close()
        sx._S = None


def main():
    global _JOB
    for tool in ("cwebp", "webpmux"):
        if not shutil.which(tool):
            sys.exit(f"needs {tool}")
    n = ANIM.n_frames()
    os.makedirs(OUT, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        _JOB = (n, tmp)
        workers = max(1, min(8, os.cpu_count() or 1))
        with mp.get_context("fork").Pool(workers) as pool:
            pool.map(_render, [list(range(1 + i, n + 1, workers)) for i in range(workers)])
        _JOB = None
        cmd = ["webpmux"]
        for k in range(1, n + 1):
            f = os.path.join(tmp, f"f-{k:05d}.png")
            w = f[:-4] + ".webp"
            Image.open(f).convert("RGB").save(f)  # opaque: no alpha channel in the WebP
            subprocess.run(["cwebp", "-quiet", "-q", "72", "-m", "6", f, "-o", w], check=True)
            cmd += ["-frame", w, f"+{round(1000 / FPS)}+0+0+0-b"]
        out = os.path.join(OUT, "readme-packs.webp")
        subprocess.run(cmd + ["-loop", "0", "-o", out], check=True)
    print(f"wrote {out} ({os.path.getsize(out) / 1e6:.1f} MB, {n} frames, {n / FPS:.1f} s)")


if __name__ == "__main__":
    if sx.live():
        ANIM.preview()
    else:
        main()
