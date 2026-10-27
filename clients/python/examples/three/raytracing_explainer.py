"""How Splinx ray traces a still life, from the first flat shape to water poured into glass, every step animated.

    python examples/three/raytracing_explainer.py RENDERS [--mp4 out.mp4] [--workers N]

Part 1 builds the scene as one would in Splinx: flat shapes drawn on the page, turned into solids, given materials,
ray traced. Part 2 shows how the ray tracer draws it, one idea a beat, each equation with a key that says what every
symbol is: rays from the eye through the pixels (in 3D), the nearest hit and its normal (a zoom), the bounding volume
hierarchy, light and soft shadows, how surfaces scatter (their lobes over the hemisphere), glass meeting water,
caustics from photons, many samples, denoising, and finally water simulated in 3D, poured into the carafe and traced
with the rest.

RENDERS is what examples/three/raytracing_still_life.py OUT --explainer --pour renders: the build steps
(stage-*.png), the convergence (prog-*.png, dn-4.png), the pour (pour-00.png …) and hero.png; with the figure's
model decimated to a few thousand faces as model-lite.obj, Part 1 draws it live too.
"""
import argparse
import math
import os

import numpy as np
from PIL import Image

from splinx import draw as sx

import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import raytracing_still_life as SL  # noqa: E402

W, H = 1280, 720
BG, INK, DIM, FAINT = "#0B0D1E", "#E9ECF6", "#8A90AC", "#2A2F4A"
RAY, GLASSC, WATERC, NORMAL, BOX, GOLD, KEY = "#FFD27A", "#9BD6F2", "#4FA3D9", "#FF8FA3", "#6E7BFF", "#E3B14D", "#9FB4FF"

# the right panel (16:9) and the left panel (the diagrams)
PANEL = (676.0, 118.0, 564.0, 317.25)
LEFT = (40.0, 96.0, 610.0, 440.0)


def memo(factory):
    """The same drawing function for the same arguments: animations find what is on screen by the function itself."""
    made = {}

    def get(*args):
        key = tuple(id(a) if isinstance(a, np.ndarray) else (tuple(a) if isinstance(a, list) else a) for a in args)
        if key not in made:
            made[key] = factory(*args)
        return made[key]
    return get


def load(folder, name, width=960):
    img = Image.open(os.path.join(folder, name)).convert("RGB")
    return np.asarray(img.resize((width, round(width * img.height / img.width)), Image.LANCZOS))


# ================================================================ text: headings, equations and their keys
@memo
def heading(part, text):
    def f():
        sx.tex(rf"\textbf{{{part}}}\quad {text}", 44, 60, 25, color=INK)
    return f


@memo
def steps(active, total):
    def f():
        for i in range(total):
            on = i == active
            sx.circle(1240 - (total - 1 - i) * 22, 54, 5.5 if on else 3.5, fill=RAY if on else FAINT, stroke=None)
    return f


@memo
def equation(tex, key):
    """An equation and, under it, what each symbol means: ``key`` is ((symbol, colour, words), …)."""
    def f():
        sx.tex(tex, 44, 588, 25, color=INK)
        for i, (sym, col, words) in enumerate(key):
            x, y = 44 + (i % 2) * 610, 626 + (i // 2) * 26
            if sym:
                sx.tex(sym, x, y, 16, color=col)
            sx.tex(words, x + (54 if sym else 0), y, 14, color=DIM)
    return f


@memo
def picture(arr, opacity=None):
    def f():
        sx.image(arr, *PANEL, name="render", smooth=True, opacity=opacity)
        sx.rect(*PANEL, fill=None, stroke=FAINT, width=1.0)
    return f



def pour_frame(frames, k):
    """The pour at fractional frame k: neighbouring renders blended, so the water flows rather than steps."""
    i = min(len(frames) - 1, int(k))
    j, f = min(len(frames) - 1, i + 1), k - int(k)
    arr = frames[i] if f < 0.02 or j == i else (frames[i] * (1 - f) + frames[j] * f).astype(np.uint8)
    sx.image(arr, *PANEL, name="render", smooth=True)
    sx.rect(*PANEL, fill=None, stroke=FAINT, width=1.0)


# ================================================================ part 1: the modelling, live
BIG = (96.0, 96.0, 1088.0, 612.0)
K = BIG[2] / SL.W   # the still life's points to the stage's


def at(x, y):
    return (BIG[0] + x * K, BIG[1] + y * K)


def path_points(d):
    """The points of an SVG path of straight segments (as raytracing_still_life writes them)."""
    import re
    return [tuple(map(float, m)) for m in re.findall(r"(-?[\d.]+),(-?[\d.]+)", d)]


def staged(d):
    """A still-life path moved onto the stage."""
    return [at(x, y) for x, y in path_points(d)]


C_GLASS, C_WATER = (staged(d) for d in SL.carafe(330))
T_GLASS, T_WATER = (staged(d) for d in SL.tumbler(520))
BALL_PROFILE = [at(x, y) for x, y in SL.sphere(655, 36)]
MODEL_BOX = (*at(690, SL.TOP - 205), 215 * K, 205 * K)
TABLE_RECT = (*at(-20, SL.TOP), (SL.W + 40) * K, 10 * K)
LITE = {"folder": None, "obj": None}


def lite_bunny():
    """The figure's model, light enough to draw live as vector faces: RENDERS/model-lite.obj (None without one)."""
    if LITE["obj"] is None and LITE["folder"]:
        path = os.path.join(LITE["folder"], "model-lite.obj")
        LITE["obj"] = open(path, "rb").read() if os.path.exists(path) else b""
    return LITE["obj"] or None


def page():
    sx.rect(*BIG, fill="#f3f1ee", stroke=None)


def flat_shapes(k):
    """The flat drawing so far: `k` from 0 (nothing) to 6 (everything), a part at a time, each traced in."""
    ink = dict(fill="#dfe6f3", stroke="#3b5bdb", width=1.6)
    parts = [("rect", TABLE_RECT), ("poly", C_GLASS), ("poly", C_WATER), ("poly", T_GLASS), ("poly", T_WATER),
             ("poly", BALL_PROFILE), ("frame", MODEL_BOX)]
    for i, (kind, g) in enumerate(parts):
        u = min(1.0, max(0.0, k - i))
        if u <= 0:
            break
        if kind == "rect":
            x, y, w, h = g
            sx.rect(x, y, w * u, h, **ink)
        elif kind == "frame":
            x, y, w, h = g
            sx.rect(x, y, w, h, fill=None, stroke="#3b5bdb", width=1.2, dash=[5, 4], opacity=100 * u)
            sx.tex("3D model (OBJ)", x + 8, y + 20, 14, color="#3b5bdb")
        else:
            n = max(2, int(round(u * len(g))))
            sx.poly(g[:n], u >= 1.0, **(ink if u >= 1.0 else dict(stroke="#3b5bdb", width=1.6, fill=None)))
            if u < 1.0:
                sx.circle(*g[n - 1], 4, fill="#3b5bdb", stroke=None)


def solids_scene(revolve, depth, model, materials):
    """The still life as live 3D solids (vector faces): each profile turned `revolve[i]` degrees (0–360), the
    table pushed back `depth` (0–1), the model shown when `model`, and the first `materials` objects in their
    materials (the rest plain white)."""
    white = dict(material="plastic", fill="#f4f4f4")
    looks = [dict(material="glass", fill="#f4f8fb", opacity=12), dict(material="water", fill="#9ccbe6", melt=False, opacity=30),
             dict(material="glass", fill="#f4f8fb", opacity=12), dict(material="water", fill="#9ccbe6", melt=False, opacity=30),
             dict(material="metal", fill="#e3b14d"), dict(material="plastic", fill="#f1ece4")]
    look = lambda i: looks[i] if i < materials else white  # noqa: E731
    parts = []
    if depth > 0:
        # the table behind the solids in depth (a vector drawing paints back to front by depth)
        parts.append(sx.extrude(sx.rect(*at(-500, SL.TOP), (SL.W + 1000) * K, 10 * K,
                                        fill="#cdbfae" if materials > 5 else "#ecebe8", stroke=None),
                                depth=700 * K * depth, material="matte", offset_z=-20 * K))
    for i, (g, z) in enumerate(((C_GLASS, -300), (C_WATER, -300), (T_GLASS, -160), (T_WATER, -160), (BALL_PROFILE, -130))):
        a = revolve[i]
        if a <= 0:
            continue
        d = "M" + " L".join(f"{x:.2f},{y:.2f}" for x, y in g) + (" Z" if i < 4 else "")
        parts.append(sx.revolve(d if i < 4 else g, angle=a, offset_z=z * K, segments=72, **look(i)))
    if model and lite_bunny():
        parts.append(sx.model(lite_bunny(), *MODEL_BOX, offset_z=-330 * K, name="bunny.obj", **look(5)))
    if parts:
        sx.solids(*parts, turn=(-13, -4, 0), perspective=22, lights="studio", light_angle=145, light_height=32,
                  ambient=38)


@memo
def modelling(k_flat, revolve_vals, depth_val, model_val, materials_val):
    """Part 1 as one drawing reading its Values: the flat shapes, then the solids replacing them."""
    def f():
        page()
        if depth_val() <= 0 and all(v() <= 0 for v in revolve_vals):
            flat_shapes(k_flat())
        else:
            solids_scene([v() for v in revolve_vals], depth_val(), model_val() > 0.5, int(materials_val()))
        # the solids framed like the renders: whatever reaches past the stage is covered
        x0, y0, w, h = BIG
        for r in ((0, 0, W, y0), (0, y0 + h, W, H - y0 - h), (0, y0, x0, h), (x0 + w, y0, W - x0 - w, h)):
            sx.rect(*r, fill=BG, stroke=None)
    return f


@memo
def stage_render(arr, opacity_val):
    def f():
        o = opacity_val()
        if o > 0:
            sx.image(arr, *BIG, name="raytraced", smooth=True, opacity=min(100.0, o))
    return f


@memo
def stage_label(n, title, words):
    def f():
        sx.rect(BIG[0], BIG[1] + BIG[3] - 64, BIG[2], 64, fill="#000000", stroke=None, opacity=55)
        sx.tex(rf"\textbf{{{n}}}\quad {title}", BIG[0] + 24, BIG[1] + BIG[3] - 34, 22, color="#FFFFFF")
        sx.tex(words, BIG[0] + 24, BIG[1] + BIG[3] - 12, 14, color="#D6DAEA")
    return f


# ================================================================ part 2a: the scene in 3D
C = np.array([0.25, 0.15, 0.33])     # the gold ball's centre and radius
R = 0.33
EYE = np.array([-0.95, -0.95, 0.85])
LIGHT, LIGHT_R = np.array([-0.45, 0.95, 1.3]), 0.13
FWD = (C - EYE) / np.linalg.norm(C - EYE)
RIGHT = np.cross(FWD, [0, 0, 1.0])
RIGHT /= np.linalg.norm(RIGHT)
UP = np.cross(RIGHT, FWD)
PLANE_C, PW, PH = EYE + 0.42 * FWD, 0.26, 0.16  # the image plane: centre and half sizes
NX, NY = 6, 4                                     # its pixels


def pixel(i, j):
    return PLANE_C + RIGHT * PW * ((i + 0.5) / NX * 2 - 1) + UP * PH * (1 - (j + 0.5) / NY * 2)


def trace(o, d):
    """Where a ray from o along unit d first meets the ball or the floor (or leaves the box)."""
    oc = o - C
    b = np.dot(oc, d)
    disc = b * b - (np.dot(oc, oc) - R * R)
    ts = []
    if disc >= 0:
        t = -b - math.sqrt(disc)
        if t > 1e-9:
            ts.append((t, "ball"))
    if d[2] < 0:
        t = -o[2] / d[2]
        p = o + t * d
        if abs(p[0]) <= 1 and abs(p[1]) <= 1:
            ts.append((t, "floor"))
    if not ts:
        return o + 3.0 * d, None
    t, what = min(ts)
    return o + t * d, what


RAYS = []
for jj in range(NY):
    for ii in range(NX):
        px = pixel(ii, jj)
        d = (px - EYE) / np.linalg.norm(px - EYE)
        RAYS.append((px, *trace(EYE, d)))
# the ray the zoom follows: one that meets the ball high up, facing the eye
MAIN = max((r for r in RAYS if r[2] == "ball"), key=lambda r: r[1][2])
P_HIT = MAIN[1]
N_HIT = (P_HIT - C) / R
D_MAIN = (P_HIT - EYE) / np.linalg.norm(P_HIT - EYE)
REFL = D_MAIN - 2 * np.dot(D_MAIN, N_HIT) * N_HIT


def disc_points(n=24):
    """Points over the light's disc."""
    k = np.arange(n)
    r = LIGHT_R * np.sqrt((k + 0.5) / n)
    a = k * 2.399963229728653
    axis = LIGHT / np.linalg.norm(LIGHT)
    u = np.cross(axis, [1.0, 0, 0])
    u /= np.linalg.norm(u)
    v = np.cross(axis, u)
    return LIGHT + np.outer(r * np.cos(a), u) + np.outer(r * np.sin(a), v)


DISC = disc_points()


def lit_fraction(P):
    """How much of the light's disc each floor point sees past the ball (a soft shadow)."""
    out = np.ones(P.shape[:-1])
    for q in DISC:
        d = q - P
        d = d / np.linalg.norm(d, axis=-1, keepdims=True)
        oc = P - C
        b = np.sum(oc * d, -1)
        c = np.sum(oc * oc, -1) - R * R
        disc = b * b - c
        t = -b - np.sqrt(np.maximum(disc, 0))
        out -= ((disc > 0) & (t > 0)) / len(DISC)
    return out


GX, GY = np.meshgrid(np.linspace(-1, 1, 70), np.linspace(-1, 1, 70), indexing="ij")
FLOOR_SOFT = lit_fraction(np.stack([GX, GY, np.zeros_like(GX)], -1))


def box_edges(lo, hi):
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    cs = [np.array([hi[0] if c & 1 else lo[0], hi[1] if c & 2 else lo[1], hi[2] if c & 4 else lo[2]]) for c in range(8)]
    pairs = [(a, b) for a in range(8) for b in range(a + 1, 8) if bin(a ^ b).count("1") == 1]
    return [(np.array([cs[a][0], cs[b][0]]), np.array([cs[a][1], cs[b][1]]), np.array([cs[a][2], cs[b][2]])) for a, b in pairs]


BOXES = [
    [((-1, -1, 0), (1, 1, 0.75))],
    [((-1, -1, -0.01), (1, 1, 0.02)), (C - R, C + R)],
    [(C - R + np.array([0, 0, R]), C + R)],
]


def lobe_surface(kind, size=0.34):
    """A scattering lobe over the hit point: the cosine lobe round the normal (matte), or a narrow lobe round the
    mirror direction (glossy), as a surface r(θ, φ)."""
    th, ph = np.meshgrid(np.linspace(0, math.pi / 2, 22), np.linspace(0, 2 * math.pi, 40), indexing="ij")
    axis = N_HIT if kind == "matte" else REFL
    t = np.cross(axis, [0, 0, 1.0])
    t /= np.linalg.norm(t)
    b = np.cross(axis, t)
    r = size * np.cos(th) if kind == "matte" else size * 1.3 * np.cos(th) ** 30
    dirs = np.sin(th)[..., None] * (np.cos(ph)[..., None] * t + np.sin(ph)[..., None] * b) + np.cos(th)[..., None] * axis
    P = P_HIT + r[..., None] * dirs
    return P[..., 0], P[..., 1], P[..., 2]


def scene3d(az, zoom=1.0, show=frozenset()):
    """The still life in 3D seen from azimuth ``az``: floor, gold ball, eye, image plane and whatever ``show`` lists
    (rays, main, hit, normal, boxes0–2, light, shadow, shadowrays, lobes, sample). ``zoom`` magnifies about the hit."""
    ox, oy, w, h = LEFT
    kw = dict(az=az, el=24, box=((-1, 1), (-1, 1), (0, 1.2)), aspect=(1, 1, 0.6), ox=ox, oy=oy, fit="sphere", res=3.0)
    shift = (0.0, 0.0)
    if zoom != 1.0:
        fx, fy, _ = sx.Scene3D(w, h, zoom=zoom, **kw).proj_local(*P_HIT)
        k = min(1.0, (zoom - 1) / 1.5)
        shift = ((w / 2 - fx) * k, (h / 2 - fy) * k)
    S = sx.Scene3D(w, h, zoom=zoom, shift=shift, **kw)
    soft = FLOOR_SOFT if "shadow" in show else np.ones_like(FLOOR_SOFT)
    base = np.array([0.80, 0.76, 0.70])
    col = (base[None, None, :] * (0.42 + 0.58 * soft[..., None]) * 255).astype(np.uint8)
    S.surface(GX, GY, np.zeros_like(GX), colors=col, shade=0.0, smooth=(1, 1))
    S.sphere(tuple(C), R, color=GOLD, n=48)
    if "light" in show:
        S.sphere(tuple(LIGHT), LIGHT_R, color="#FFF1C2", n=20, shade=0.0)
    if "lobes" in show:
        S.surface(*lobe_surface("matte"), colors=np.full((22, 40, 3), (255, 143, 163), np.uint8), alpha=150, shade=0.3)
        S.surface(*lobe_surface("glossy"), colors=np.full((22, 40, 3), (159, 180, 255), np.uint8), alpha=170, shade=0.3)
    S.place("scene3d")
    # the eye, its image plane and pixel grid
    corners = [PLANE_C + s1 * RIGHT * PW + s2 * UP * PH for s1, s2 in ((-1, -1), (1, -1), (1, 1), (-1, 1), (-1, -1))]
    S.lines([tuple(np.array(corners).T)], col=INK, w=1.2, hidden=False)
    for i in range(1, NX):
        a, b = PLANE_C + RIGHT * PW * (i / NX * 2 - 1) - UP * PH, PLANE_C + RIGHT * PW * (i / NX * 2 - 1) + UP * PH
        S.lines([tuple(np.array([a, b]).T)], col=DIM, w=0.6, hidden=False)
    for j in range(1, NY):
        a, b = PLANE_C - RIGHT * PW + UP * PH * (1 - j / NY * 2), PLANE_C + RIGHT * PW + UP * PH * (1 - j / NY * 2)
        S.lines([tuple(np.array([a, b]).T)], col=DIM, w=0.6, hidden=False)
    for c in corners[:4]:
        S.lines([tuple(np.array([EYE, c]).T)], col=FAINT, w=0.6, dash=[3, 3], hidden=False)
    ex, ey, _ = S.proj(*EYE)
    sx.circle(ex, ey, 5, fill=INK, stroke=None)
    sx.tex("eye", ex - 10, ey + 22, 13, color=DIM)
    if "rays" in show:
        for _, hit, what in RAYS:
            S.lines([tuple(np.array([EYE, hit]).T)], col=RAY, w=0.8 if what else 0.5, hidden=False)
    if "main" in show:
        S.lines([tuple(np.array([EYE, P_HIT]).T)], col="#FFFFFF", w=2.0, hidden=False)
    levels = [k for k in range(3) if f"boxes{k}" in show]
    for k in levels:
        for lo, hi in BOXES[k]:
            S.lines(box_edges(lo, hi), col=BOX, w=1.8 if k == max(levels) else 0.8, hidden=False)
    if "hit" in show:
        hx, hy, _ = S.proj(*P_HIT)
        sx.circle(hx, hy, 4.5, fill="#FFFFFF", stroke=None)
    if "normal" in show:
        S.arrow(tuple(P_HIT), tuple(P_HIT + 0.42 * N_HIT), color=NORMAL, width=2.0, tip=8, render="vector")
        tx, ty, _ = S.proj(*(P_HIT + 0.5 * N_HIT))
        sx.tex(r"$\mathbf{n}$", tx + 4, ty, 18, color=NORMAL)
    if "shadowrays" in show:
        for q in (np.array([0.75, 0.55, 0.0]), np.array([0.62, 0.42, 0.0]), np.array([0.9, 0.3, 0.0])):
            S.lines([tuple(np.array([q, LIGHT]).T)], col=RAY, w=0.9, dash=[4, 3], hidden=True)
            qx, qy, _ = S.proj(*q)
            sx.circle(qx, qy, 3, fill=INK, stroke=None)
    if "sample" in show:
        S.arrow(tuple(P_HIT), tuple(P_HIT + 0.5 * REFL), color=KEY, width=1.6, tip=7, render="vector")


@memo
def scene_at(az_value, zoom_value, show):
    def f():
        scene3d(az_value(), zoom_value(), show=show)
    return f


# ================================================================ part 2b: glass meets water (side view)
GL = dict(cx=330.0, out_w=86.0, in_w=78.0, top=180.0, floor=470.0)


def refract2(d, n, eta):
    c = -(d[0] * n[0] + d[1] * n[1])
    k = 1 - eta * eta * (1 - c * c)
    if k < 0:
        return None
    t = (eta * d[0] + (eta * c - math.sqrt(k)) * n[0], eta * d[1] + (eta * c - math.sqrt(k)) * n[1])
    m = math.hypot(*t)
    return (t[0] / m, t[1] / m)


def glass_path():
    """A ray from the left through the glass wall straight into the water (1.5 → 1.333), across, and out."""
    cx, ow, iw = GL["cx"], GL["out_w"], GL["in_w"]
    a = (cx - ow, 380.0)
    d0 = (math.cos(math.radians(16)), math.sin(math.radians(16)))
    start = (a[0] - 240 * d0[0], a[1] - 240 * d0[1])
    d1 = refract2(d0, (-1.0, 0.0), 1 / 1.5)
    b = (cx - iw, a[1] + (cx - iw - a[0]) * d1[1] / d1[0])
    d2 = refract2(d1, (-1.0, 0.0), 1.5 / 1.333)
    c = (cx + iw, b[1] + (cx + iw - b[0]) * d2[1] / d2[0])
    d3 = refract2(d2, (-1.0, 0.0), 1.333 / 1.5)
    e = (cx + ow, c[1] + (cx + ow - c[0]) * d3[1] / d3[0])
    d4 = refract2(d3, (-1.0, 0.0), 1.5)
    out = (e[0] + 150 * d4[0], e[1] + 150 * d4[1])
    return start, a, b, c, e, out


GLASS_PATH = glass_path()


def glass_static():
    cx, ow, iw, top, fl = GL["cx"], GL["out_w"], GL["in_w"], GL["top"], GL["floor"]
    sx.rect(80, fl, 560, 12, fill="#1B1F36", stroke=None)
    sx.rect(cx - iw, 300, 2 * iw, fl - 8 - 300, fill=WATERC, stroke=None, opacity=30)
    sx.line(cx - iw, 300, cx + iw, 300, stroke=WATERC, width=1.4)
    for x0, x1 in ((cx - ow, cx - iw), (cx + iw, cx + ow)):
        sx.rect(x0, top, x1 - x0, fl - top, fill=GLASSC, stroke=None, opacity=35)
    sx.rect(cx - ow, fl - 8, 2 * ow, 8, fill=GLASSC, stroke=None, opacity=35)
    sx.tex("glass", cx - ow - 4, top - 10, 14, color=GLASSC)
    sx.tex("water", cx - 18, 290, 14, color=WATERC)


def glass_ray():
    s, a, b, c, e, out = GLASS_PATH
    sx.line(*s, *a, stroke=RAY, width=2.2)
    sx.line(*a, *b, stroke=RAY, width=2.0)
    sx.line(*b, *c, stroke=WATERC, width=2.2)
    sx.line(*c, *e, stroke="#9FD8F5", width=2.0)
    sx.arrow(e, out, col="#BFE6FF", w=2.0, head=6)


def glass_marks():
    s, a, b, c, e, out = GLASS_PATH
    for p in (a, b):
        sx.line(p[0] - 30, p[1], p[0] + 30, p[1], stroke=DIM, width=1.0, dash=[3, 3])
    sx.tex(r"$\theta_1$", a[0] - 46, a[1] - 8, 15, color=INK)
    sx.tex(r"$\theta_2$", b[0] + 8, b[1] + 22, 15, color=INK)
    sx.tex(r"$\eta = 1.5$", GL["cx"] - GL["out_w"] - 70, 440, 13, color=GLASSC)
    sx.tex(r"$\eta = 1.333$", GL["cx"] - 30, 450, 13, color=WATERC)


# ================================================================ part 2c: caustics (side view)
BALL = (330.0, 260.0, 74.0)
FLOOR_Y = 500.0


def photon_paths():
    """Parallel light from above through a glass ball onto the floor (Snell's law at both surfaces)."""
    cx, cy, r = BALL
    out = []
    for x in np.linspace(cx - r * 0.96, cx + r * 0.96, 27):
        dy = math.sqrt(r * r - (x - cx) ** 2)
        a = (x, cy - dy)
        d1 = refract2((0.0, 1.0), ((a[0] - cx) / r, (a[1] - cy) / r), 1 / 1.5)
        bx, by = a[0] - cx, a[1] - cy
        t = -2 * (bx * d1[0] + by * d1[1])
        b = (a[0] + t * d1[0], a[1] + t * d1[1])
        d2 = refract2(d1, ((cx - b[0]) / r, (cy - b[1]) / r), 1.5)
        if d2 is None or d2[1] <= 0:
            continue
        out.append(((x, 90.0), a, b, (b[0] + (FLOOR_Y - b[1]) / d2[1] * d2[0], FLOOR_Y)))
    return out


PHOTONS = photon_paths()
# the caustic's peak when every photon has landed (the curve rises towards it)
FULL_DENSITY = max(1e-9, max(np.sum(np.clip(1 - np.abs(np.array([p[3][0] for p in PHOTONS]) - x) / 14.0, 0, None))
                             for x in np.linspace(120, 560, 120)))


def caustic_static():
    cx, cy, r = BALL
    sx.rect(80, FLOOR_Y, 560, 12, fill="#1B1F36", stroke=None)
    sx.circle(cx, cy, r, fill=GLASSC, stroke=GLASSC, width=1.6, opacity=30)
    sx.tex("light from the lamp", 96, 84, 14, color=DIM)


def photon_rays():
    for s, a, b, f in PHOTONS:
        sx.polyline([s, a, b, f], stroke=RAY, width=0.7)


def _along(path, s):
    """The point at arc length `s` along a polyline (and the polyline up to it)."""
    out = [path[0]]
    for a, b in zip(path, path[1:]):
        L = math.hypot(b[0] - a[0], b[1] - a[1])
        if s <= L:
            k = max(0.0, s) / L if L > 0 else 0.0
            q = (a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1]))
            return q, out + [q]
        s -= L
        out.append(b)
    return path[-1], out


def _length(path):
    return sum(math.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(path, path[1:]))


@memo
def photon_flight(u_val):
    """Photons shot from the lamp, one after another: each a short bright streak along its real path (bending into
    and out of the glass ball), a dot where it lands; the caustic's brightness rises with the photons landed."""
    paths = [[s_, a, b, f] for s_, a, b, f in PHOTONS]
    order = np.argsort([abs(p[0][0] - BALL[0]) for p in paths])  # the middle ones first: the focus builds
    delays = {int(i): k / len(paths) * 0.8 for k, i in enumerate(order)}

    def f():
        u = u_val()
        landed = []
        for i, path in enumerate(paths):
            L = _length(path)
            t = (u - delays[i]) / 0.35
            if t <= 0:
                continue
            if t >= 1:
                landed.append(path[-1])
                continue
            # the streak: the last 40 pt of its way, the head bright
            pts = [_along(path, max(0.0, t * L - 40.0 + 40.0 * k / 8))[0] for k in range(9)]
            head = pts[-1]
            sx.polyline(pts, stroke=RAY, width=2.0)
            sx.circle(*head, 3.2, fill="#FFFFFF", stroke=None)
        if landed:
            sx.dots(landed, r=2.6, col="#FFF1C2")
            xs = np.linspace(120, 560, 120)
            hits = np.array([q[0] for q in landed])
            dens = np.array([np.sum(np.clip(1 - np.abs(hits - x) / 14.0, 0, None)) for x in xs])
            dens = dens / FULL_DENSITY * 90
            sx.polyline(np.c_[xs, FLOOR_Y - 6 - dens], stroke="#FFF1C2", width=1.6)
            sx.tex(r"$E_c(\mathbf{x})$", 520, FLOOR_Y - 70, 15, color="#FFF1C2")
    return f


def photon_dots():
    sx.dots([p[3] for p in PHOTONS], r=2.6, col="#FFF1C2")
    xs = np.linspace(120, 560, 120)
    hits = np.array([p[3][0] for p in PHOTONS])
    dens = np.array([np.sum(np.clip(1 - np.abs(hits - x) / 14.0, 0, None)) for x in xs])
    dens = dens / max(dens.max(), 1e-9) * 90
    sx.polyline(np.c_[xs, FLOOR_Y - 6 - dens], stroke="#FFF1C2", width=1.6)
    sx.tex(r"$E_c(\mathbf{x})$", 520, FLOOR_Y - 70, 15, color="#FFF1C2")


# ================================================================ part 2d: denoising (a zoomed patch)
def patch(arr, x0, y0, w, h, scale):
    """Pixels of `arr` as big squares (nearest)."""
    p = arr[y0:y0 + h, x0:x0 + w]
    return np.repeat(np.repeat(p, scale, 0), scale, 1)


def edge_window(clean, w=48, h=30):
    """The w × h window of `clean` (a 960-wide render) across the gold ball's left edge against the table: a sharp
    edge between two smooth surfaces, where blurring would show at once."""
    c = clean.astype(float)
    # the ball: the only strongly golden pixels (red well above blue)
    ys, xs = np.nonzero(c[..., 0] - c[..., 2] > 90)
    cy, left = int(np.median(ys)), int(np.percentile(xs, 1))
    return max(0, left - w // 2), max(0, cy - h // 2)


def atrous_passes(noisy, guide, passes=5):
    """The edge-avoiding À-trous filter's passes over a noisy patch, the clean picture standing in for its guides
    (the surface colour, normal and depth the film records at each pixel's first hit). → the patch after each pass."""
    E = noisy.astype(float) / 255.0
    G = guide.astype(float) / 255.0
    kern = np.array([1, 4, 6, 4, 1]) / 16.0
    out = []
    for k in range(passes):
        step = 1 << k
        acc = np.zeros_like(E)
        wsum = np.zeros(E.shape[:2])
        for dy in range(-2, 3):
            for dx in range(-2, 3):
                sh = np.roll(np.roll(E, dy * step, 0), dx * step, 1)
                gs = np.roll(np.roll(G, dy * step, 0), dx * step, 1)
                ww = kern[dy + 2] * kern[dx + 2] * np.exp(-np.sum((G - gs) ** 2, -1) / 0.004)
                acc += sh * ww[..., None]
                wsum += ww
        E = acc / wsum[..., None]
        out.append((np.clip(E, 0, 1) * 255).astype(np.uint8))
    return out


@memo
def pixel_patch(arr):
    def f():
        sx.image(arr, 70, 110, 528, 330, name="patch", smooth=False)
        sx.rect(70, 110, 528, 330, fill=None, stroke=FAINT, width=1.0)
    return f


@memo
def taps(step, guide):
    """The filter's 25 taps round the patch's middle pixel, `step` pixels apart. A tap whose guide colour differs
    from the middle's (across an edge) counts for little: drawn hollow and grey, the others filled by their weight."""
    cell = 528 / 48
    cx_i, cy_i = 24, 15
    g = guide.astype(float) / 255.0

    def f():
        for i in range(-2, 3):
            for j in range(-2, 3):
                xi, yi = cx_i + i * step, cy_i + j * step
                if not (0 <= xi < 48 and 0 <= yi < 30):
                    continue
                x, y = 70 + (xi + 0.5) * cell, 110 + (yi + 0.5) * cell
                k = (1, 4, 6, 4, 1)
                wgt = k[i + 2] * k[j + 2] / 36
                across = np.sum((g[yi, xi] - g[cy_i, cx_i]) ** 2) > 0.01
                if across:
                    sx.rect(x - cell / 2, y - cell / 2, cell, cell, fill=None, stroke=DIM, width=1.0)
                    sx.line(x - cell / 3, y - cell / 3, x + cell / 3, y + cell / 3, stroke=DIM, width=1.0)
                else:
                    sx.rect(x - cell / 2, y - cell / 2, cell, cell, fill=RAY, stroke=None, opacity=30 + 60 * wgt)
                    sx.rect(x - cell / 2, y - cell / 2, cell, cell, fill=None, stroke=RAY, width=1.2)
        sx.circle(70 + (cx_i + 0.5) * cell, 110 + (cy_i + 0.5) * cell, 3.5, fill="#FFFFFF", stroke=None)
    return f


@memo
def pass_label(k, step):
    def f():
        sx.tex("raw: 4 samples" if k == 0 else rf"after pass {k}: taps {step} apart", 70, 468, 16,
               color=RAY if k else INK)
    return f


# ================================================================ part 2e: the liquid (side view)
def particle_cup(n_rows=7):
    rng = np.random.default_rng(3)
    pts = []
    for row in range(n_rows):
        for k in range(12):
            pts.append((180 + k * 26 + (row % 2) * 13 + rng.normal(0, 2), 452 - row * 22 + rng.normal(0, 2)))
    stream = [(330 + rng.normal(0, 5), 140 + k * 22) for k in range(8)]
    return np.array(pts + stream)


PARTS = particle_cup()


def cup_outline():
    sx.polyline([(160, 160), (160, 476), (500, 476), (500, 160)], stroke=GLASSC, width=2.0)


def particles():
    sx.dots(PARTS, r=4.5, col=WATERC)


def kernel_ring():
    p = PARTS[30]
    h = 50.0
    sx.circle(p[0], p[1], h, fill=WATERC, stroke=RAY, width=1.4, opacity=12)
    for q in PARTS:
        if 0 < math.hypot(*(q - p)) < h:
            sx.line(p[0], p[1], q[0], q[1], stroke=RAY, width=0.8)
    sx.circle(p[0], p[1], 5.5, fill=RAY, stroke=None)
    sx.tex(r"$h$", p[0] + h * 0.7 + 4, p[1] - h * 0.7, 15, color=RAY)


def _phi(x, y):
    x, y = np.asarray(x, float), np.asarray(y, float)
    out = np.zeros(np.broadcast(x, y).shape)
    for p in PARTS:
        d2 = ((x - p[0]) ** 2 + (y - p[1]) ** 2) / (2.5 * 13) ** 2
        out = out + np.clip(1 - d2, 0, None) ** 3
    return out


def liquid_outline():
    """The water's surface: where the summed bumps reach 0.66."""
    plot = sx.Plot(140, 110, 380, 386, (140, 520), (496, 110))
    plot.implicit(_phi, 0.66, col="#BFE6FF", w=2.2)


def _noise_plot(k):
    x0, y0, w, h = 110.0, 170.0, 440.0, 260.0
    ns = [1, 4, 16, 64, 256]
    sx.line(x0, y0 + h, x0 + w, y0 + h, stroke=DIM, width=1.0)
    sx.line(x0, y0, x0, y0 + h, stroke=DIM, width=1.0)
    u = np.linspace(0, 1, 60)
    sx.polyline([(x0 + w * v, y0 + h - h * 4 ** (-2 * v)) for v in u], stroke=GLASSC, width=1.6)
    for i, n in enumerate(ns):
        sx.tex(str(n), x0 + w * i / 4 - 6, y0 + h + 18, 12, color=DIM)
    sx.circle(x0 + w * k / 4, y0 + h - h / math.sqrt(ns[k]), 5, fill=RAY, stroke=None)
    sx.tex(rf"$N = {ns[k]}$", x0 + w - 70, y0 + 20, 20, color=INK)
    sx.tex(r"noise", x0 - 52, y0 + 12, 14, color=DIM)
    sx.tex(r"samples per pixel", x0 + w / 2 - 50, y0 + h + 40, 14, color=DIM)


@memo
def noise_plot(k):
    return lambda: _noise_plot(k)


# ================================================================ the sequence
def switch(old, new, a, b, *extra, label=None, duration=1.0, total=10):
    """One beat to the next: the old heading out, then the new one in with whatever else changes."""
    sx.play(sx.FadeOut(heading(*old)), duration=0.35)
    sx.play(sx.FadeIn(heading(*new)), sx.CrossFade(steps(a, total), steps(b, total)), *extra, duration=duration, label=label)


def build(folder):
    LITE["folder"] = folder
    hero = load(folder, "hero.png")
    hero_full = load(folder, "hero.png", 1440)
    hero_stage = load(folder, "hero.png", 1360)
    hero960 = load(folder, "hero.png")
    prog960 = {n: load(folder, f"prog-{n}.png") for n in (1, 4, 16, 64, 256)}
    # the stage's renders at full resolution (the noisiest at the stage's own, under the request's size limit)
    prog = {n: load(folder, f"prog-{n}.png", 1088 if n < 64 else 1360) for n in (1, 4, 16, 64, 256)}
    seq = [1, 4, 16, 64, 256]
    dn4 = load(folder, "dn-4.png")
    pour = [load(folder, f"pour-{k:02d}.png") for k in range(46)]
    total = 10

    sx.background(BG)
    full = lambda: sx.image(hero_full, 0, 0, W, H, name="hero", smooth=True)  # noqa: E731
    title = lambda: (sx.rect(0, H - 150, W, 150, fill="#000000", stroke=None, opacity=45),  # noqa: E731
                     sx.tex(r"\textbf{Ray tracing a still life in Splinx}", 56, H - 86, 34, color="#FFFFFF"),
                     sx.tex("from flat shapes to water in glass, step by step", 58, H - 48, 17, color="#D6DAEA"))
    sx.play(sx.FadeIn(full), duration=1.2, label="title")
    sx.play(sx.FadeIn(title, shift=(0, 10)), duration=0.9)
    sx.wait(1.8)
    sx.play(sx.FadeOut(title), sx.FadeOut(full), duration=0.9)

    # ---------------------------------------------------------------- part 1: model it, then ray trace it
    k_flat = sx.Value(0.0)
    rev = [sx.Value(0.0) for _ in range(5)]
    depth, model_on, mats = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)
    scene = modelling(k_flat, rev, depth, model_on, mats)
    L1 = stage_label(1, "Draw flat shapes", "a rectangle for the table, the profile of each vessel's wall, a half "
                     "circle for the ball, a frame for the model")
    L2 = stage_label(2, "Shape them in 3D", "Revolve turns each profile about its axis, Extrude pushes the table back, "
                     "the bunny comes in as an OBJ model")
    L3 = stage_label(3, "Give them materials", "glass, water, gold, ceramic, stone, still vector faces you can edit")
    L4 = stage_label(4, "Ray trace", "Render: Ray traced. A first noisy picture at once, sharper with every sample")
    sx.play(sx.FadeIn(scene), sx.FadeIn(L1), duration=0.8, label="1 draw")
    sx.play(k_flat.to(7.0), duration=5.0, ease="linear")
    sx.wait(0.6)
    sx.play(sx.CrossFade(L1, L2), duration=0.6, label="2 shape")
    sx.play(depth.to(1.0), rev[0].to(360.0), rev[1].to(360.0), duration=1.8)
    sx.play(rev[2].to(360.0), rev[3].to(360.0), duration=1.4)
    sx.play(rev[4].to(360.0), duration=1.0)
    sx.play(model_on.to(1.0), duration=0.2)
    sx.wait(0.8)
    sx.play(sx.CrossFade(L2, L3), duration=0.6, label="3 materials")
    for m in range(1, 7):
        sx.play(mats.to(float(m)), duration=0.15)
        sx.wait(0.45)
    sx.wait(0.6)
    # ray traced: the renders over the vector picture, each fading in on the last
    ops = {n: sx.Value(0.0) for n in seq} | {"hero": sx.Value(0.0)}
    layers = [stage_render(prog[n], ops[n]) for n in seq] + [stage_render(hero_stage, ops["hero"])]
    for layer in layers:
        sx.add(layer)
    sx.play(sx.CrossFade(L3, L4), ops[1].to(100.0), duration=1.0, label="4 ray trace")
    for n in seq[1:]:
        sx.play(ops[n].to(100.0), duration=0.7)
    sx.play(ops["hero"].to(100.0), duration=0.9)
    sx.wait(1.4)
    sx.remove(scene)
    for layer in layers[:-1]:
        sx.remove(layer)
    sx.play(sx.FadeOut(layers[-1]), sx.FadeOut(L4), duration=0.8)

    # ---------------------------------------------------------------- part 2: how it works
    az, zm = sx.Value(-62.0), sx.Value(1.0)
    eq_ray = equation(r"$\mathbf{r}(t) = \mathbf{o} + t\,\boldsymbol{\omega}$",
                      ((r"$\mathbf{o}$", INK, "the eye: where every ray starts"),
                       (r"$\boldsymbol{\omega}$", RAY, "the direction through one pixel"),
                       (r"$t$", KEY, "how far along the ray"), (r"$\mathbf{r}(t)$", INK, "the point that far along")))
    show1 = frozenset({"rays"})
    sx.play(sx.FadeIn(heading("I", "Rays from the eye, one per pixel")), sx.FadeIn(steps(0, total)),
            sx.FadeIn(scene_at(az, zm, show1)), sx.FadeIn(picture(hero)), duration=1.2, label="rays")
    sx.play(sx.FadeIn(eq_ray), az.to(-40.0), duration=2.6)
    sx.wait(0.8)

    show2 = frozenset({"main", "hit", "normal"})
    eq_hit = equation(r"$t^{*} = \min_i \, t_i, \qquad \mathbf{x} = \mathbf{o} + t^{*}\boldsymbol{\omega}$",
                      ((r"$t_i$", KEY, "where the ray meets triangle i"), (r"$t^{*}$", KEY, "the nearest: what the pixel shows"),
                       (r"$\mathbf{x}$", INK, "the point it hits"), (r"$\mathbf{n}$", NORMAL, "the surface's normal there")))
    switch(("I", "Rays from the eye, one per pixel"), ("II", "The nearest hit, and its normal"), 0, 1,
           sx.CrossFade(scene_at(az, zm, show1), scene_at(az, zm, show2)), sx.CrossFade(eq_ray, eq_hit), label="hit")
    sx.play(zm.to(2.6), duration=1.8)
    sx.wait(1.4)
    sx.play(zm.to(1.0), duration=1.2)

    eq_bvh = equation(r"$C = A_L N_L + A_R N_R$",
                      ((r"$A$", BOX, "a box's surface area: the chance a ray crosses it"),
                       (r"$N$", INK, "how many triangles it holds"), (r"$C$", KEY, "the work a split costs: the lowest wins"),
                       (r"", DIM, "a ray tests a few dozen boxes, not every triangle")))
    showb = [frozenset({"main", "hit", "boxes0"}), frozenset({"main", "hit", "boxes0", "boxes1"}),
             frozenset({"main", "hit", "boxes0", "boxes1", "boxes2"})]
    switch(("II", "The nearest hit, and its normal"), ("III", "Boxes in boxes find it fast"), 1, 2,
           sx.CrossFade(scene_at(az, zm, show2), scene_at(az, zm, showb[0])), sx.CrossFade(eq_hit, eq_bvh), label="bvh")
    for a, b in zip(showb, showb[1:]):
        sx.play(sx.CrossFade(scene_at(az, zm, a), scene_at(az, zm, b)), duration=0.9)
    sx.wait(1.2)

    show3 = frozenset({"light", "shadow", "shadowrays", "main", "hit"})
    eq_light = equation(r"$L \mathrel{+}= \boldsymbol{\beta}\, f\, \cos\theta_\ell\, E_\ell\, T_\ell$",
                        ((r"$E_\ell$", RAY, "how strong the light is"), (r"$\cos\theta_\ell$", KEY, "light at a slant spreads thinner"),
                         (r"$T_\ell$", INK, "1 if that point of the light is seen, 0 if blocked"),
                         (r"$f$", NORMAL, "how much the surface sends towards the eye")))
    switch(("III", "Boxes in boxes find it fast"), ("IV", "Light, and soft shadows"), 2, 3,
           sx.CrossFade(scene_at(az, zm, showb[2]), scene_at(az, zm, show3)), sx.CrossFade(eq_bvh, eq_light),
           label="light", duration=1.2)
    sx.play(az.to(-20.0), duration=2.4)
    sx.wait(1.0)

    show4 = frozenset({"light", "shadow", "main", "hit", "normal", "lobes", "sample"})
    eq_render = equation(r"$L_o = \int_{\Omega} f\, L_i \cos\theta \; d\boldsymbol{\omega}_i$",
                         ((r"$L_o$", INK, "the light leaving towards the eye"), (r"$L_i$", RAY, "light arriving from each direction"),
                          (r"$f$", NORMAL, "the lobe: how the surface scatters it"), (r"$\Omega$", KEY, "every direction above the surface")))
    eq_mc = equation(r"$L_o \approx \frac{1}{N} \sum_{k=1}^{N} \frac{f\, L_i \cos\theta_k}{p(\boldsymbol{\omega}_k)}$",
                     ((r"$\boldsymbol{\omega}_k$", KEY, "a random direction, drawn from the lobe"),
                      (r"$p$", KEY, "how likely that direction was"), (r"$N$", INK, "samples: more, less noise"),
                      (r"", DIM, "pink: matte lobe round the normal; blue: glossy lobe round the mirror")))
    switch(("IV", "Light, and soft shadows"), ("V", "How surfaces scatter light"), 3, 4,
           sx.CrossFade(scene_at(az, zm, show3), scene_at(az, zm, show4)), sx.CrossFade(eq_light, eq_render),
           label="lobes", duration=1.2)
    sx.play(zm.to(2.0), duration=1.4)
    sx.wait(1.0)
    sx.play(sx.CrossFade(eq_render, eq_mc), duration=1.2)
    sx.wait(1.4)
    sx.play(zm.to(1.0), duration=1.0)

    eq_snell = equation(r"$\eta_1 \sin\theta_1 = \eta_2 \sin\theta_2$",
                        ((r"$\eta$", GLASSC, "how much a material slows light: glass 1.5, water 1.333"),
                         (r"$\theta$", INK, "the angle to the surface's normal"),
                         (r"", DIM, "glass to water bends only a little: their speeds are close"),
                         (r"", DIM, "the water overlaps the wall a hair; the glass wins there")))
    switch(("V", "How surfaces scatter light"), ("VI", "Glass meets water"), 4, 5,
           sx.FadeOut(scene_at(az, zm, show4)), sx.FadeIn(glass_static), sx.CrossFade(eq_mc, eq_snell), label="glass")
    sx.play(sx.Create(glass_ray), duration=1.6)
    sx.play(sx.FadeIn(glass_marks), duration=0.8)
    sx.wait(1.6)

    eq_caustic = equation(r"$E_c(\mathbf{x}) = \frac{3}{\pi r^2} \sum_i \Phi_i \left(1 - \frac{d_i}{r}\right)$",
                          ((r"$\Phi_i$", RAY, "the light one photon carries"), (r"$d_i$", INK, "its distance from x"),
                           (r"$r$", KEY, "the gather radius"), (r"$E_c$", "#FFF1C2", "the focused light: bright where photons crowd")))
    hero_crop = np.asarray(Image.fromarray(hero).crop((260, 300, 720, 420)).resize((960, 250), Image.LANCZOS))
    crop = lambda: (sx.image(hero_crop, PANEL[0], PANEL[1] + PANEL[3] + 18, PANEL[2], 132, name="crop", smooth=True),  # noqa: E731
                    sx.rect(PANEL[0], PANEL[1] + PANEL[3] + 18, 210, 26, fill="#000000", stroke=None, opacity=55),
                    sx.tex("the caustics in the render", PANEL[0] + 10, PANEL[1] + PANEL[3] + 36, 14, color="#FFFFFF"))
    switch(("VI", "Glass meets water"), ("VII", "Caustics: light traced from the lamp"), 5, 6,
           sx.FadeOut(glass_static), sx.FadeOut(glass_ray), sx.FadeOut(glass_marks), sx.FadeIn(caustic_static),
           sx.CrossFade(eq_snell, eq_caustic), label="caustics")
    shot = sx.Value(0.0)
    sx.add(photon_flight(shot))
    sx.play(shot.to(1.2), duration=4.0, ease="linear")
    sx.play(sx.FadeIn(photon_rays), duration=0.8)
    sx.play(sx.FadeIn(crop), duration=0.8)
    sx.wait(1.6)

    eq_n = equation(r"$\sigma_N = \frac{\sigma_1}{\sqrt{N}}$",
                    ((r"$N$", INK, "samples per pixel"), (r"$\sigma$", KEY, "the noise left"),
                     (r"", DIM, "four times the samples, half the noise"), (r"", DIM, "the picture sharpens while it refines")))
    switch(("VII", "Caustics: light traced from the lamp"), ("VIII", "Many samples"), 6, 7,
           sx.FadeOut(caustic_static), sx.FadeOut(photon_rays), sx.FadeOut(photon_flight(shot)), sx.FadeOut(crop),
           sx.CrossFade(picture(hero), picture(prog960[1])), sx.CrossFade(eq_caustic, eq_n), sx.FadeIn(noise_plot(0)),
           label="samples")
    for k in range(1, 5):
        sx.play(sx.CrossFade(picture(prog960[seq[k - 1]]), picture(prog960[seq[k]])),
                sx.CrossFade(noise_plot(k - 1), noise_plot(k)), duration=0.8)
    sx.wait(0.8)

    # a patch across an edge (the gold ball against the table): the raw pixels, then each pass of the filter
    x0, y0 = edge_window(hero960)
    raw = prog960[4][y0:y0 + 30, x0:x0 + 48]
    guide = hero960[y0:y0 + 30, x0:x0 + 48]
    stages = [raw] + atrous_passes(raw, guide)
    big = [np.repeat(np.repeat(a, 11, 0), 11, 1) for a in stages]
    mark = lambda: sx.rect(PANEL[0] + PANEL[2] * x0 / 960, PANEL[1] + PANEL[3] * y0 / 540, PANEL[2] * 48 / 960,  # noqa: E731
                           PANEL[3] * 30 / 540, fill=None, stroke=RAY, width=1.6)
    eq_dn = equation(r"$E'_p = \frac{\sum_q h_q\, w_{pq}\, E_q}{\sum_q h_q\, w_{pq}}$",
                     ((r"$q$", RAY, "25 taps round pixel p, twice as far apart each pass"),
                      (r"$h_q$", INK, "a smooth bell: nearer taps count more"),
                      (r"$w_{pq}$", NORMAL, "near zero across an edge: those taps (crossed out) are left out"),
                      (r"", DIM, "five passes reach 61 pixels: the noise smooths, the edge stays sharp")))
    switch(("VIII", "Many samples"), ("IX", "Denoising, without blurring edges"), 7, 8,
           sx.FadeOut(noise_plot(4)), sx.FadeIn(pixel_patch(big[0])), sx.FadeIn(pass_label(0, 0)),
           sx.CrossFade(picture(prog960[256]), picture(prog960[4])), sx.FadeIn(mark), sx.CrossFade(eq_n, eq_dn),
           label="denoise")
    sx.wait(0.8)
    for k in range(1, 6):
        step = 1 << (k - 1)
        sx.play(sx.FadeIn(taps(step, guide)), duration=0.5)
        sx.play(sx.CrossFade(pixel_patch(big[k - 1]), pixel_patch(big[k])), sx.CrossFade(pass_label(k - 1, step // 2), pass_label(k, step)),
                duration=0.8)
        sx.play(sx.FadeOut(taps(step, guide)), duration=0.3)
    sx.play(sx.CrossFade(picture(prog960[4]), picture(dn4)), duration=1.0)
    sx.wait(1.4)

    eq_sph = equation(r"$\rho_i = \sum_j W(\mathbf{p}_i - \mathbf{p}_j), \qquad C_i = \frac{\rho_i}{\rho_0} - 1$",
                      ((r"$\mathbf{p}_i$", WATERC, "a particle of water"), (r"$W$", RAY, "a bump: near particles count, far ones don't"),
                       (r"$\rho_i$", INK, "how crowded it is round particle i"), (r"$C_i$", KEY, "too crowded? push apart until C = 0")))
    eq_surf = equation(r"$\phi(\mathbf{x}) = \sum_i k\left(\lVert \mathbf{x} - \mathbf{p}_i \rVert\right) = 0.66, \qquad "
                       r"\mathbf{n} = -\nabla\phi \,/\, \lVert\nabla\phi\rVert$",
                       ((r"$\phi$", "#BFE6FF", "how much water is near x"), (r"$0.66$", "#BFE6FF", "the level that is the surface: traced as triangles"),
                        (r"$\mathbf{n}$", NORMAL, "its normal: where the water thins fastest"),
                        (r"", DIM, "then it is one more water body: refracting, in the glass, casting caustics")))
    pour_k = sx.Value(0.0)
    switch(("IX", "Denoising, without blurring edges"), ("X", "Water, simulated in 3D and ray traced"), 8, 9,
           sx.FadeOut(pixel_patch(big[5])), sx.FadeOut(pass_label(5, 16)), sx.FadeOut(mark), sx.FadeIn(cup_outline), sx.FadeIn(particles), sx.CrossFade(eq_dn, eq_sph),
           sx.CrossFade(picture(dn4), picture(pour[0])), label="water")
    sx.remove(picture(pour[0]))
    sx.add(lambda: pour_frame(pour, pour_k()))
    sx.play(sx.FadeIn(kernel_ring), duration=0.8)
    sx.play(pour_k.to(22.0), duration=2.4, ease="linear")
    sx.play(sx.FadeOut(kernel_ring), sx.Create(liquid_outline), sx.CrossFade(eq_sph, eq_surf), duration=1.4)
    sx.play(pour_k.to(45.0), duration=2.6, ease="linear")
    sx.wait(1.6)

    sx.play(sx.FadeIn(full), duration=1.2, label="finale")
    end = lambda: (sx.rect(0, H - 110, W, 110, fill="#000000", stroke=None, opacity=45),  # noqa: E731
                   sx.tex(r"\texttt{sx.solids(\dots, render=\textquotedbl raytraced\textquotedbl, pour=\{\dots\})}", 56,
                          H - 50, 22, color="#FFFFFF"))
    sx.play(sx.FadeIn(end, shift=(0, 8)), duration=0.9)
    sx.wait(2.5)
    return sx.Anim("raytracing", W, H, fps=30)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("renders")
    ap.add_argument("--mp4")
    ap.add_argument("--workers", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    a = ap.parse_args()
    anim = build(a.renders)
    if a.mp4:
        print(anim.mp4(a.mp4, scale=1.5, bg=BG, workers=a.workers))
    else:
        anim.preview()
