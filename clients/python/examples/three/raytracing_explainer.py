"""How Splinx ray traces a still life, from the first flat shape to water poured into glass, every step animated.

    python examples/three/raytracing_explainer.py RENDERS [--mp4 out.mp4] [--workers N]

Part 1 builds the scene as one would in Splinx: flat shapes drawn on the page, turned into solids, given materials,
ray traced. Part 2 shows how the ray tracer draws it, one idea a beat, each equation with a key that says what every
symbol is: rays from the eye through the pixels (in 3D), the nearest hit and its normal (a zoom), the bounding volume
hierarchy, light and soft shadows, how surfaces scatter (their lobes over the hemisphere), glass meeting water,
caustics from photons, many samples, denoising, and finally water simulated in 3D, poured into the carafe and traced
with the rest.

RENDERS is what examples/three/raytracing_still_life.py OUT --explainer --pour renders: the build steps
(stage-*.png), the convergence (prog-*.png, dn-4.png), the pour (pour-00.png …) and hero.png.
"""
import argparse
import math
import os

import numpy as np
from PIL import Image

from splinx import draw as sx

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


# ================================================================ part 1: building the scene
BIG = (96.0, 96.0, 1088.0, 612.0)


@memo
def big_picture(arr, crop=None):
    """A render filling the stage, or the part ``crop`` (x0, y0, x1, y1 as shares of it) zoomed to fill it."""
    def f():
        img = arr
        if crop is not None:
            h, w = arr.shape[:2]
            x0, y0, x1, y1 = (int(crop[0] * w), int(crop[1] * h), int(crop[2] * w), int(crop[3] * h))
            img = np.asarray(Image.fromarray(arr[y0:y1, x0:x1]).resize((960, 540), Image.LANCZOS))
        sx.image(img, *BIG, name="stage", smooth=True)
        sx.rect(*BIG, fill=None, stroke=FAINT, width=1.0)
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
    kw = dict(az=az, el=24, box=((-1, 1), (-1, 1), (0, 1.2)), aspect=(1, 1, 0.6), ox=ox, oy=oy, fit="sphere", res=2.0)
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
            S.lines([tuple(np.array([EYE, hit]).T)], col=RAY, w=0.8 if what else 0.5, hidden=True)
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


def caustic_static():
    cx, cy, r = BALL
    sx.rect(80, FLOOR_Y, 560, 12, fill="#1B1F36", stroke=None)
    sx.circle(cx, cy, r, fill=GLASSC, stroke=GLASSC, width=1.6, opacity=30)
    sx.tex("light from the lamp", 96, 84, 14, color=DIM)


def photon_rays():
    for s, a, b, f in PHOTONS:
        sx.polyline([s, a, b, f], stroke=RAY, width=0.7)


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


@memo
def pixel_patch(arr):
    def f():
        sx.image(arr, 70, 110, 528, 330, name="patch", smooth=False)
        sx.rect(70, 110, 528, 330, fill=None, stroke=FAINT, width=1.0)
    return f


@memo
def taps(step, edge_x):
    """The À-trous filter's 25 taps round one pixel, `step` pixels apart; taps across the edge at x = edge_x fade."""
    cell = 528 / 48
    cxp, cyp = 70 + 24 * cell, 110 + 15 * cell

    def f():
        for i in range(-2, 3):
            for j in range(-2, 3):
                x, y = cxp + i * step * cell, cyp + j * step * cell
                if not (70 <= x <= 598 and 110 <= y <= 440):
                    continue
                across = (x - edge_x) * (cxp - edge_x) < 0
                k = (1, 4, 6, 4, 1)
                wgt = k[i + 2] * k[j + 2] / 36
                col = DIM if across else RAY
                sx.rect(x - cell / 2, y - cell / 2, cell, cell, fill=col, stroke=None, opacity=12 if across else 25 + 60 * wgt)
                sx.rect(x - cell / 2, y - cell / 2, cell, cell, fill=None, stroke=col, width=1.0)
        sx.tex(rf"pass with taps {step} apart", 70, 468, 15, color=RAY)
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
    hero = load(folder, "hero.png")
    hero_full = load(folder, "hero.png", 1440)
    stage = {k: load(folder, f"stage-{k}.png") for k in ("flat", "shaped", "materials")}
    prog = {n: load(folder, f"prog-{n}.png") for n in (1, 4, 16, 64, 256)}
    dn4 = load(folder, "dn-4.png")
    pour = [load(folder, f"pour-{k:02d}.png", 720) for k in range(46)]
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

    # ---------------------------------------------------------------- part 1: build it
    L1 = stage_label(1, "Draw flat shapes", "a rectangle for the table, the profile of each vessel's wall, a half "
                     "circle for the ball, a frame for the model")
    L2 = stage_label(2, "Shape them in 3D", "Revolve turns each profile about its axis, Extrude pushes the table back, "
                     "the bunny comes in as an OBJ model")
    L3 = stage_label(3, "Give them materials", "glass, water, gold, ceramic, stone, still drawn as vector faces")
    L4 = stage_label(4, "Ray trace", "Render: Ray traced. A first noisy picture at once, sharper with every sample")
    flat_zoom = big_picture(stage["flat"], (0.22, 0.12, 0.5, 0.8))
    sx.play(sx.FadeIn(big_picture(stage["flat"])), sx.FadeIn(L1), duration=1.0, label="1 draw")
    sx.wait(1.0)
    sx.play(sx.CrossFade(big_picture(stage["flat"]), flat_zoom), duration=1.2)
    sx.wait(1.2)
    sx.play(sx.CrossFade(flat_zoom, big_picture(stage["flat"])), duration=0.9)
    sx.play(sx.CrossFade(big_picture(stage["flat"]), big_picture(stage["shaped"])), sx.CrossFade(L1, L2), duration=1.2,
            label="2 shape")
    sx.wait(1.6)
    sx.play(sx.CrossFade(big_picture(stage["shaped"]), big_picture(stage["materials"])), sx.CrossFade(L2, L3),
            duration=1.2, label="3 materials")
    sx.wait(1.6)
    sx.play(sx.CrossFade(big_picture(stage["materials"]), big_picture(prog[1])), sx.CrossFade(L3, L4), duration=1.0,
            label="4 ray trace")
    seq = [1, 4, 16, 64, 256]
    for a, b in zip(seq, seq[1:]):
        sx.play(sx.CrossFade(big_picture(prog[a]), big_picture(prog[b])), duration=0.7)
    sx.play(sx.CrossFade(big_picture(prog[256]), big_picture(hero)), duration=0.9)
    sx.wait(1.4)
    sx.play(sx.FadeOut(big_picture(hero)), sx.FadeOut(L4), duration=0.8)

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
    sx.play(sx.Create(photon_rays), duration=2.0)
    sx.play(sx.FadeIn(photon_dots), duration=1.0)
    sx.play(sx.FadeIn(crop), duration=0.8)
    sx.wait(1.6)

    eq_n = equation(r"$\sigma_N = \frac{\sigma_1}{\sqrt{N}}$",
                    ((r"$N$", INK, "samples per pixel"), (r"$\sigma$", KEY, "the noise left"),
                     (r"", DIM, "four times the samples, half the noise"), (r"", DIM, "the picture sharpens while it refines")))
    switch(("VII", "Caustics: light traced from the lamp"), ("VIII", "Many samples"), 6, 7,
           sx.FadeOut(caustic_static), sx.FadeOut(photon_rays), sx.FadeOut(photon_dots), sx.FadeOut(crop),
           sx.CrossFade(picture(hero), picture(prog[1])), sx.CrossFade(eq_caustic, eq_n), sx.FadeIn(noise_plot(0)),
           label="samples")
    for k in range(1, 5):
        sx.play(sx.CrossFade(picture(prog[seq[k - 1]]), picture(prog[seq[k]])),
                sx.CrossFade(noise_plot(k - 1), noise_plot(k)), duration=0.8)
    sx.wait(0.8)

    # a patch across the carafe's left wall: glass on one side, the wall behind on the other
    edge_x = 70 + 528 * 0.56
    raw_patch = patch(prog[4], 240, 230, 48, 30, 11)
    dn_patch = patch(dn4, 240, 230, 48, 30, 11)
    eq_dn = equation(r"$E'_p = \frac{\sum_q h_q\, w_{pq}\, E_q}{\sum_q h_q\, w_{pq}}$",
                     ((r"$q$", RAY, "25 taps round pixel p, spread wider each pass"),
                      (r"$h_q$", INK, "a smooth bell: nearer taps count more"),
                      (r"$w_{pq}$", NORMAL, "small across an edge (normal, colour, depth differ)"),
                      (r"", DIM, "so the noise smooths out and the edges stay sharp")))
    switch(("VIII", "Many samples"), ("IX", "Denoising, without blurring edges"), 7, 8,
           sx.FadeOut(noise_plot(4)), sx.FadeIn(pixel_patch(raw_patch)), sx.CrossFade(picture(prog[256]), picture(prog[4])),
           sx.CrossFade(eq_n, eq_dn), label="denoise")
    sx.play(sx.FadeIn(taps(1, edge_x)), duration=0.6)
    for a, b in ((1, 2), (2, 4), (4, 8)):
        sx.play(sx.CrossFade(taps(a, edge_x), taps(b, edge_x)), duration=0.7)
        sx.wait(0.3)
    sx.play(sx.FadeOut(taps(8, edge_x)), sx.CrossFade(pixel_patch(raw_patch), pixel_patch(dn_patch)),
            sx.CrossFade(picture(prog[4]), picture(dn4)), duration=1.2)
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
           sx.FadeOut(pixel_patch(dn_patch)), sx.FadeIn(cup_outline), sx.FadeIn(particles), sx.CrossFade(eq_dn, eq_sph),
           sx.CrossFade(picture(dn4), picture(pour[0])), label="water")
    sx.remove(picture(pour[0]))
    sx.add(lambda: picture(pour[min(45, int(pour_k()))])())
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
