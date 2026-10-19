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
W, H, FPS, SCALE, DURATION = 720, 420, 24, 2.0, 10.0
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


def tube(P, r, m=12):
    """Points (n, m, 3) of a tube of radius r around the curve P (n, 3), framed by parallel transport."""
    T = np.gradient(P, axis=0)
    T /= np.linalg.norm(T, axis=1, keepdims=True)
    N = np.cross(T[0], [0.3, 0.5, 0.8])
    N /= np.linalg.norm(N)
    Ns = []
    for tk in T:
        N = N - (N @ tk) * tk
        N /= np.linalg.norm(N)
        Ns.append(N)
    Ns = np.array(Ns)
    B = np.cross(T, Ns)
    a = np.linspace(0, 2 * np.pi, m)
    return P[:, None, :] + r * (np.cos(a)[None, :, None] * Ns[:, None, :] + np.sin(a)[None, :, None] * B[:, None, :])


def turn(P, yaw, pitch, roll=0.0):
    """P (…, 3) turned about z by yaw, then x by pitch, then y by roll (radians)."""
    c, s = math.cos(yaw), math.sin(yaw)
    P = P @ np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]])
    c, s = math.cos(pitch), math.sin(pitch)
    P = P @ np.array([[1, 0, 0], [0, c, s], [0, -s, c]])
    c, s = math.cos(roll), math.sin(roll)
    return P @ np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]])


def rgb(hexcol):
    return np.array([int(hexcol[i:i + 2], 16) for i in (1, 3, 5)], float)


def caffeine():
    """Caffeine's atoms {name: (element, xyz)} and bonds [(a, b, order)]: the flat purine rings in the xz plane,
    the methyl hydrogens off it."""
    at = {}
    hexa = {"C5": 30, "C6": 90, "N1": 150, "C2": 210, "N3": 270, "C4": 330}
    for nm, deg in hexa.items():
        at[nm] = np.array([1.4 * math.cos(math.radians(deg)), 1.4 * math.sin(math.radians(deg))])
    c5 = np.array([1.4 * math.cos(math.radians(30)) + 0.963, 0.0])
    for nm, deg in (("N7", 72), ("C8", 0), ("N9", -72)):
        at[nm] = c5 + 1.191 * np.array([math.cos(math.radians(deg)), math.sin(math.radians(deg))])
    out = lambda nm, c: (at[nm] - c) / np.linalg.norm(at[nm] - c)  # noqa: E731
    z = np.zeros(2)
    at["O2"], at["O6"] = at["C2"] + 1.23 * out("C2", z), at["C6"] + 1.23 * out("C6", z)
    at["H8"] = at["C8"] + 1.08 * out("C8", c5)
    atoms = {nm: ("C" if nm[0] == "C" else nm[0], np.array([p[0], 0.0, p[1]])) for nm, p in at.items()}
    bonds = [("N1", "C2", 1), ("C2", "N3", 1), ("N3", "C4", 1), ("C4", "C5", 2), ("C5", "C6", 1), ("C6", "N1", 1),
             ("C5", "N7", 1), ("N7", "C8", 1), ("C8", "N9", 2), ("N9", "C4", 1), ("C2", "O2", 2), ("C6", "O6", 2),
             ("C8", "H8", 1)]
    for n_at, ref in (("N1", z), ("N3", z), ("N7", c5)):
        d = out(n_at, ref)
        o = np.array([d[0], 0.0, d[1]])
        cm = atoms[n_at][1] + 1.47 * o
        atoms["M" + n_at] = ("C", cm)
        bonds.append((n_at, "M" + n_at, 1))
        side = np.array([-o[2], 0.0, o[0]])
        for q, phi in enumerate((90, 210, 330)):
            a = math.radians(phi)
            hp = cm + 1.09 * (0.334 * o + 0.943 * (math.cos(a) * side + math.sin(a) * np.array([0, 1.0, 0])))
            atoms[f"H{n_at}{q}"] = ("H", hp)
            bonds.append(("M" + n_at, f"H{n_at}{q}", 1))
    centre = np.mean([p for _, p in atoms.values()], axis=0)
    return {k: (e, p - centre) for k, (e, p) in atoms.items()}, bonds


ATOMS, BONDS = caffeine()
ELEMENT = {"C": (PERI, 0.36), "N": (SKY, 0.36), "O": (VIOLET, 0.36), "H": (FROST, 0.21)}
SOON_ALPHA = 0.62  # how strongly the art of packs still to come shows


def _scene(x, y, w, h, L, zoom):
    """A 3D panel on the box seen from the front (x right, z up), the cube (-L, L)³ at a fixed scale."""
    return sx.Scene3D(w, h, camera=sx.Camera(-90, 0, zoom), box=((-L, L),) * 3, aspect=(1, 1, 1), fit="sphere",
                      ox=x, oy=y, margin=0, res=2.0)


def _place_soft(S):
    """Place a 3D panel's image, partly transparent (a pack still to come)."""
    S.img[..., 3] = (S.img[..., 3] * SOON_ALPHA).astype(np.uint8)
    S.place()


def chemistry(t, x, y, w, h):
    """Caffeine, ball and stick, turning slowly: a pack still to come."""
    S = _scene(x, y, w, h, 4.0, 1.72)
    yaw, pitch, roll = math.radians(48 * math.sin(t / 1.8)), math.radians(16 + 8 * math.sin(t / 2.9)), t / 2.6
    pos = {k: turn(p, yaw, pitch, roll) for k, (_, p) in ATOMS.items()}
    normal = turn(np.array([0, 1.0, 0]), yaw, pitch, roll)
    for k, (e, _) in ATOMS.items():
        col, r = ELEMENT[e]
        S.sphere(tuple(pos[k]), r, col, n=14, shade=0.6)
    for a, b, order in BONDS:
        p, q = pos[a], pos[b]
        d = (q - p) / np.linalg.norm(q - p)
        side = np.cross(d, normal)
        offs = [0.0] if order == 1 else [-0.11, 0.11]
        for o in offs:
            for (s0, s1), end in (((0.0, 0.5), a), ((0.5, 1.0), b)):
                seg = p + side * o + np.outer(np.linspace(s0, s1, 3), q - p)
                X = tube(seg, 0.09 if order == 1 else 0.065, m=10)
                col = np.broadcast_to(rgb(ELEMENT[ATOMS[end][0]][0]), X.shape[:2] + (3,))
                S.surface(X[..., 0], X[..., 1], X[..., 2], colors=col, smooth=(1, 1), shade=0.5)
    _place_soft(S)


def backbone():
    """A small fold's backbone: an alpha helix, a loop, then a beta hairpin (two strands and a tight turn)."""
    pts = []
    for a in np.radians(np.arange(0, 2.5 * 360 + 1, 25)):
        pts.append([-13 + 13 * a / np.radians(900), 2.3 * math.cos(a), 2.3 * math.sin(a)])
    pts += [[1.2, 2.6, 1.6], [2.4, 2.9, 0.4]]
    xs = np.arange(3.4, 12.6, 1.7)
    pts += [[v, 2.3, 0.3 * (-1) ** i] for i, v in enumerate(xs)]
    for a in np.radians(np.arange(60, -61, -30)):
        pts.append([12.9 + 2.0 * math.cos(a), 2.3 * math.sin(a), 0.0])
    pts += [[v, -2.3, 0.3 * (-1) ** i] for i, v in enumerate(xs[::-1])]
    pts += [[2.4, -2.9, 0.8], [1.6, -3.2, 2.0]]
    C = np.array(pts, float)
    out = []
    for i in range(len(C) - 1):  # Catmull-Rom through the control points
        p0, p1, p2, p3 = C[max(i - 1, 0)], C[i], C[i + 1], C[min(i + 2, len(C) - 1)]
        for s in np.linspace(0, 1, 5, endpoint=False):
            out.append(0.5 * (2 * p1 + (p2 - p0) * s + (2 * p0 - 5 * p1 + 4 * p2 - p3) * s ** 2
                              + (3 * p1 - p0 - 3 * p2 + p3) * s ** 3))
    out.append(C[-1])
    P = np.array(out)
    return P - [(P[:, 0].max() + P[:, 0].min()) / 2, 0, 0]


FOLD = backbone()
FOLD_COL = sx.cmap(np.linspace(0, 1, len(FOLD)), 0, 1, [(0, SKY), (0.5, VIOLET), (1, PALE)]).astype(float)


def proteins(t, x, y, w, h):
    """A small fold (an alpha helix into a beta hairpin) as a tube coloured from N to C, turning about its long
    axis: a pack still to come."""
    S = _scene(x, y, w, h, 15.0, 3.3)
    P = turn(FOLD, math.radians(8 * math.sin(t / 3.0)), 2 * math.pi * t / 12.0)
    X = tube(P, 0.6, m=12)
    S.surface(X[..., 0], X[..., 1], X[..., 2], colors=np.repeat(FOLD_COL[:, None, :], X.shape[1], 1),
              smooth=(1, 1), shade=0.55)
    _place_soft(S)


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
    ("Chemistry", "coming soon", chemistry, True),
    ("Protein structures", "coming soon", proteins, True),
]
COLS, MARGIN, GAP, TITLE_H = 3, 22, 12, 30
POP, STAGGER, START = 0.45, 0.22, 0.2


def boxes():
    rows = math.ceil(len(TILES) / COLS)
    tw = (W - 2 * MARGIN - (COLS - 1) * GAP) / COLS
    th = (H - 2 * MARGIN - (rows - 1) * GAP) / rows
    return [(MARGIN + (i % COLS) * (tw + GAP), MARGIN + (i // COLS) * (th + GAP), tw, th) for i in range(len(TILES))]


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
