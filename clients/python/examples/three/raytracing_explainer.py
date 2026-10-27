"""How Splinx's ray tracer draws a picture, step by step: rays from the eye, the nearest hit and the bounding volume
hierarchy, light and soft shadows, bounces and the rendering equation, glass and water, many samples, denoising.

    python examples/three/raytracing_explainer.py RENDERS [--mp4 out.mp4] [--webp out.webp] [--stills 3,20]

RENDERS holds the ray-traced still life rendered by examples/three/raytracing_still_life.py: ``hero.png`` (512 samples)
and ``prog-1.png`` … ``prog-256.png`` (no denoising), ``dn-4.png`` (4 samples, denoised). The diagram on the left is a
side view of that scene; every ray in it follows the same laws the renderer does (Snell's law with the real refractive
indices, the mirror reflection about the normal).
"""
import argparse
import math
import os

import numpy as np
from PIL import Image

from splinx import draw as sx

W, H = 1280, 720
BG, INK, DIM, FAINT = "#0B0D1E", "#E9ECF6", "#8A90AC", "#2A2F4A"
RAY, GLASSC, WATERC, NORMAL, BOX, GOLD = "#FFD27A", "#9BD6F2", "#4FA3D9", "#FF8FA3", "#6E7BFF", "#E3B14D"
SERIF = 24

# ---------------------------------------------------------------- the side view
EYE = (70.0, 330.0)
PLANE_X, PLANE_Y = 150.0, (250.0, 410.0)
TABLE_Y = 500.0
SPHERE = (300.0, 470.0, 30.0)
LIGHT = (230.0, 160.0, 16.0)
CX = 440.0                      # the carafe's axis
OUT_W, IN_W = 58.0, 52.0        # its wall: outer and inner half widths
WATER_Y = 425.0                 # the water's surface
N_GLASS, N_WATER = 1.5, 1.333


def carafe_outline(half, bottom, neck):
    right = [(CX + half, bottom), (CX + half, 395), (CX + neck, 345), (CX + neck, 315), (CX + neck + 3, 309)]
    return [(2 * CX - x, y) for x, y in reversed(right)] + right


def unit(v):
    n = math.hypot(*v)
    return (v[0] / n, v[1] / n)


def refract(d, n, eta):
    """Snell's law: direction d (unit) through a surface with normal n (unit, against d), index ratio eta."""
    c = -(d[0] * n[0] + d[1] * n[1])
    k = 1 - eta * eta * (1 - c * c)
    if k < 0:
        return None
    return unit((eta * d[0] + (eta * c - math.sqrt(k)) * n[0], eta * d[1] + (eta * c - math.sqrt(k)) * n[1]))


def at_x(p, d, x):
    t = (x - p[0]) / d[0]
    return (x, p[1] + t * d[1])


# ray 1: from the eye to the gold sphere
P_HIT = (SPHERE[0] + SPHERE[2] * math.cos(math.radians(200)), SPHERE[1] + SPHERE[2] * math.sin(math.radians(200)))
N_HIT = unit((P_HIT[0] - SPHERE[0], P_HIT[1] - SPHERE[1]))
# ray 2: from the eye into the carafe: air → glass → water → glass → air through its straight walls
A_HIT = (CX - OUT_W, 440.0)
D0 = unit((A_HIT[0] - EYE[0], A_HIT[1] - EYE[1]))
D1 = refract(D0, (-1.0, 0.0), 1 / N_GLASS)
B_HIT = at_x(A_HIT, D1, CX - IN_W)
D2 = refract(D1, (-1.0, 0.0), N_GLASS / N_WATER)
C_HIT = at_x(B_HIT, D2, CX + IN_W)
D3 = refract(D2, (-1.0, 0.0), N_WATER / N_GLASS)
E_HIT = at_x(C_HIT, D3, CX + OUT_W)
D4 = refract(D3, (-1.0, 0.0), N_GLASS)
EXIT = (E_HIT[0] + 120 * D4[0], E_HIT[1] + 120 * D4[1])
REFL = (A_HIT[0] - 44 * D0[0], A_HIT[1] + 44 * D0[1])   # the Fresnel reflection: mirrored about the wall's normal


def penumbra_point():
    """A point on the table behind the sphere that sees part of the light's disc: the line to the disc's centre
    misses the sphere by less than its radius, the line to its lower edge by more."""
    def miss(q, l):
        d = unit((l[0] - q[0], l[1] - q[1]))
        v = (SPHERE[0] - q[0], SPHERE[1] - q[1])
        return abs(v[0] * d[1] - v[1] * d[0])
    for x in np.linspace(300, 420, 600):
        q = (float(x), TABLE_Y)
        if miss(q, LIGHT[:2]) < SPHERE[2] < miss(q, (LIGHT[0] + LIGHT[2], LIGHT[1])):
            return q
    return (360.0, TABLE_Y)


Q_SHADE = penumbra_point()

# ---------------------------------------------------------------- the right panel
PANEL = (676.0, 150.0, 564.0, 317.25)    # x, y, w, h (16:9)


def load(folder, name, width=960):
    """A render, scaled to `width` pixels (each frame sends its images: they stay small enough for one request)."""
    img = Image.open(os.path.join(folder, name)).convert("RGB")
    return np.asarray(img.resize((width, round(width * img.height / img.width)), Image.LANCZOS))


# ---------------------------------------------------------------- drawing parts
def memo(factory):
    """The same drawing function for the same arguments: animations find what is on screen by the function itself,
    so a part faded in by ``heading(1, …)`` is faded out by ``heading(1, …)`` again."""
    made = {}

    def get(*args):
        key = tuple(id(a) if isinstance(a, np.ndarray) else a for a in args)
        if key not in made:
            made[key] = factory(*args)
        return made[key]
    return get


@memo
def heading(n, text):
    def f():
        sx.tex(rf"\textbf{{{n}}}\quad {text}", 44, 64, 26, color=INK)
    return f


@memo
def steps(active):
    def f():
        for i in range(7):
            on = i == active
            sx.circle(1052 + i * 26, 58, 6 if on else 4, fill=RAY if on else FAINT, stroke=None)
    return f


def scene_static():
    # image plane, eye, frustum
    sx.line(PLANE_X, PLANE_Y[0], PLANE_X, PLANE_Y[1], stroke=DIM, width=1.4)
    for k in range(9):
        y = PLANE_Y[0] + k * (PLANE_Y[1] - PLANE_Y[0]) / 8
        sx.line(PLANE_X - 4, y, PLANE_X + 4, y, stroke=DIM, width=1.0)
    for y in PLANE_Y:
        sx.line(*EYE, PLANE_X, y, stroke=FAINT, width=1.0, dash=[4, 4])
    sx.circle(*EYE, 7, fill=INK, stroke=None)
    sx.tex("eye", EYE[0] - 14, EYE[1] + 28, 14, color=DIM)
    sx.tex("pixels", PLANE_X - 22, PLANE_Y[0] - 12, 14, color=DIM)
    # table
    sx.rect(200, TABLE_Y, 430, 14, fill="#1B1F36", stroke=None)
    sx.line(200, TABLE_Y, 630, TABLE_Y, stroke=DIM, width=1.4)
    # sphere
    sx.circle(SPHERE[0], SPHERE[1], SPHERE[2], fill="#3A2F17", stroke=GOLD, width=2.0)
    # carafe: water, then the glass wall's two outlines
    sx.poly([(CX - IN_W, WATER_Y), (CX + IN_W, WATER_Y), (CX + IN_W, 490), (CX - IN_W, 490)], True,
            fill=WATERC, stroke=None, opacity=28)
    sx.line(CX - IN_W, WATER_Y, CX + IN_W, WATER_Y, stroke=WATERC, width=1.4)
    sx.poly(carafe_outline(OUT_W, TABLE_Y, 20), False, stroke=GLASSC, width=2.0)
    sx.poly(carafe_outline(IN_W, 490, 14), False, stroke=GLASSC, width=1.0, opacity=70)
    sx.line(CX - OUT_W, TABLE_Y, CX + OUT_W, TABLE_Y, stroke=GLASSC, width=2.0)
    # light
    for r, op in ((34, 10), (24, 22)):
        sx.circle(LIGHT[0], LIGHT[1], r, fill=RAY, stroke=None, opacity=op)
    sx.circle(LIGHT[0], LIGHT[1], LIGHT[2], fill=RAY, stroke=None)
    sx.tex("light", LIGHT[0] + 26, LIGHT[1] + 5, 14, color=DIM)


def ray1():
    sx.line(*EYE, *P_HIT, stroke=RAY, width=2.2)


def hit_point():
    sx.circle(*P_HIT, 5, fill=INK, stroke=None)


def normal_arrow():
    sx.arrow(P_HIT, (P_HIT[0] + 46 * N_HIT[0], P_HIT[1] + 46 * N_HIT[1]), col=NORMAL, w=1.8, head=6)
    sx.tex(r"$\mathbf{n}$", P_HIT[0] + 52 * N_HIT[0] - 8, P_HIT[1] + 52 * N_HIT[1] - 4, 18, color=NORMAL)


@memo
def bvh_boxes(level):
    """The hierarchy's boxes: the root, then its two children, then the sphere's leaf."""
    boxes = [[(196, 296, 634, 518)], [(196, 436, 334, 518), (378, 296, 504, 518)], [(266, 436, 334, 504)]]

    def f():
        for lv in range(level + 1):
            for x0, y0, x1, y1 in boxes[lv]:
                sx.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke=BOX, width=1.6 if lv == level else 1.0,
                        dash=None if lv == level else [5, 4], opacity=100 if lv == level else 55)
    return f


def shadow_rays():
    sx.line(*P_HIT, *LIGHT[:2], stroke=RAY, width=1.4, dash=[6, 5])


def penumbra():
    # the shadow on the table: dark core, soft edges
    # the shadow on the table: a dark core under the sphere, fading out over the penumbra
    for k in range(10):
        w = 110 - 9 * k
        sx.rect(Q_SHADE[0] - w / 2, TABLE_Y - 4, w, 5, fill="#000000", stroke=None, opacity=12 + 4 * k)
    lit = (LIGHT[0] + LIGHT[2], LIGHT[1])
    sx.line(*Q_SHADE, *lit, stroke=RAY, width=1.2, dash=[3, 4])
    sx.line(*Q_SHADE, *LIGHT[:2], stroke=DIM, width=1.2, dash=[3, 4])
    sx.circle(*Q_SHADE, 3.5, fill=INK, stroke=None)


def lobe():
    """The surface's scattering: a cosine (diffuse) lobe round the normal and a glossy one round the mirror
    direction, as polar curves."""
    t = np.linspace(-math.pi / 2, math.pi / 2, 90)
    base = math.atan2(N_HIT[1], N_HIT[0])
    diffuse = [(P_HIT[0] + 40 * math.cos(a) * math.cos(base + a), P_HIT[1] + 40 * math.cos(a) * math.sin(base + a))
               for a in t]
    sx.poly(diffuse, True, fill=NORMAL, stroke=NORMAL, width=1.2, opacity=30)


def bounce():
    d = unit((N_HIT[0] + 0.55, N_HIT[1] - 0.2))
    sx.arrow(P_HIT, (P_HIT[0] + 190 * d[0], P_HIT[1] + 190 * d[1]), col=RAY, w=1.8, head=6)
    sx.tex("to the sky", P_HIT[0] + 150 * d[0] + 8, P_HIT[1] + 150 * d[1] - 8, 14, color=DIM)


def ray2():
    sx.line(*EYE, *A_HIT, stroke=RAY, width=2.2)


def refracted():
    sx.line(*A_HIT, *B_HIT, stroke=RAY, width=2.0)
    sx.line(*B_HIT, *C_HIT, stroke=WATERC, width=2.2)
    sx.line(*C_HIT, *E_HIT, stroke="#9FD8F5", width=2.0)
    sx.arrow(E_HIT, EXIT, col="#BFE6FF", w=2.0, head=6)


def fresnel():
    sx.arrow(A_HIT, REFL, col=RAY, w=1.2, head=5)
    sx.tex(r"$F$", REFL[0] - 6, REFL[1] - 12, 16, color=RAY)


def angles():
    sx.line(A_HIT[0] - 36, A_HIT[1], A_HIT[0] + 36, A_HIT[1], stroke=DIM, width=1.0, dash=[3, 3])
    sx.tex(r"$\theta_1$", A_HIT[0] - 52, A_HIT[1] - 10, 15, color=INK)
    sx.tex(r"$\theta_2$", A_HIT[0] + 14, A_HIT[1] + 24, 15, color=INK)


@memo
def formula(tex, y=630, size=SERIF):
    def f():
        sx.tex(tex, 44, y, size, color=INK)
    return f


@memo
def note(text, y=676):
    def f():
        sx.tex(text, 44, y, 15, color=DIM)
    return f


@memo
def picture(arr, opacity=None):
    def f():
        sx.image(arr, *PANEL, name="render", smooth=True, opacity=opacity)
        sx.rect(*PANEL, fill=None, stroke=FAINT, width=1.0)
    return f


@memo
def caption(text):
    def f():
        sx.tex(text, PANEL[0], PANEL[1] + PANEL[3] + 30, 15, color=DIM)
    return f


@memo
def pixel_marker(px, py):
    def f():
        x = PANEL[0] + px * PANEL[2]
        y = PANEL[1] + py * PANEL[3]
        sx.rect(x - 7, y - 7, 14, 14, fill=None, stroke=RAY, width=2.0)
    return f


@memo
def counter(n):
    def f():
        sx.tex(rf"$N = {n}$", PANEL[0] + PANEL[2] - 90, PANEL[1] + PANEL[3] + 30, 18, color=INK)
    return f


@memo
def noise_plot(k):
    """σ ∝ 1/√N on log axes below the picture, the current N marked."""
    x0, y0, w, h = PANEL[0] + 40, 560.0, 300.0, 110.0
    ns = [1, 4, 16, 64, 256]

    def f():
        sx.line(x0, y0 + h, x0 + w, y0 + h, stroke=DIM, width=1.0)
        sx.line(x0, y0, x0, y0 + h, stroke=DIM, width=1.0)
        pts = [(x0 + w * i / 4, y0 + h - h * (1 / math.sqrt(n))) for i, n in enumerate(ns)]
        u = np.linspace(0, 1, 60)
        curve = [(x0 + w * v, y0 + h - h * 4 ** (-2 * v)) for v in u]
        sx.polyline(curve, stroke=GLASSC, width=1.6)
        for i, n in enumerate(ns):
            sx.tex(str(n), x0 + w * i / 4 - 6, y0 + h + 18, 12, color=DIM)
        sx.circle(*pts[k], 5, fill=RAY, stroke=None)
        sx.tex(r"noise $\propto 1/\sqrt{N}$", x0 + w + 16, y0 + 30, 15, color=GLASSC)
    return f


@memo
def wipe(raw, smooth, u):
    """The raw render on the left of a line at u (0–1 of the width), the denoised one on its right."""
    def f():
        x0, y0, w, h = PANEL
        cut = int(round(u * raw.shape[1]))
        img = np.concatenate([raw[:, :cut], smooth[:, cut:]], axis=1) if 0 < cut < raw.shape[1] else (raw if cut >= raw.shape[1] else smooth)
        sx.image(img, x0, y0, w, h, name="wipe", smooth=True)
        sx.line(x0 + u * w, y0, x0 + u * w, y0 + h, stroke=INK, width=1.5)
        sx.tex("raw", x0 + 10, y0 + h - 12, 14, color=INK)
        sx.tex("denoised", x0 + w - 80, y0 + h - 12, 14, color=INK)
    return f


# ---------------------------------------------------------------- the sequence
def build(folder):
    hero = load(folder, "hero.png")
    hero_full = load(folder, "hero.png", 1440)
    prog = {n: load(folder, f"prog-{n}.png") for n in (1, 4, 16, 64, 256)}
    dn4 = load(folder, "dn-4.png")

    sx.background(BG)
    # title over the finished picture
    full = lambda: sx.image(hero_full, 0, 0, W, H, name="hero", smooth=True)  # noqa: E731
    title = lambda: (sx.rect(0, H - 150, W, 150, fill="#000000", stroke=None, opacity=45),  # noqa: E731
                     sx.tex(r"\textbf{How a ray tracer draws a picture}", 56, H - 86, 34, color="#FFFFFF"),
                     sx.tex("Splinx · 3D and Materials · ray traced", 58, H - 48, 17, color="#D6DAEA"))
    sx.play(sx.FadeIn(full), duration=1.2, label="the picture")
    sx.play(sx.FadeIn(title, shift=(0, 10)), duration=0.9)
    sx.wait(1.6)
    sx.play(sx.FadeOut(title), sx.FadeOut(full), duration=0.9)

    # 1 · rays from the eye
    sx.play(sx.FadeIn(heading(1, "Rays from the eye")), sx.FadeIn(steps(0)), sx.Create(scene_static),
            sx.FadeIn(picture(hero)), duration=1.6, label="1 rays")
    sx.play(sx.GrowArrow(ray1), duration=1.0)
    sx.play(sx.PassingFlash(ray1, color="#FFFFFF", width=4, length=0.3), sx.FadeIn(pixel_marker(0.690, 0.735)),
            duration=0.9)
    sx.play(sx.Write(formula(r"$\mathbf{r}(t) = \mathbf{o} + t\,\boldsymbol{\omega}, \quad t > 0$")), duration=1.2)
    sx.play(sx.FadeIn(note("one ray through each pixel, from the eye o in direction ω")), duration=0.6)
    sx.wait(1.0)

    # 2 · the nearest hit
    sx.play(sx.FadeOut(heading(1, "Rays from the eye")), duration=0.35)
    sx.play(sx.FadeIn(heading(2, "The nearest hit")), sx.FadeOut(steps(0)), sx.FadeIn(steps(1)), duration=0.6, label="2 hit")
    sx.play(sx.Create(bvh_boxes(0)), duration=0.7)
    sx.play(sx.Create(bvh_boxes(1)), duration=0.7)
    sx.play(sx.Create(bvh_boxes(2)), duration=0.7)
    sx.play(sx.FadeIn(hit_point), sx.GrowArrow(normal_arrow), duration=0.8)
    sx.play(sx.TransformMatchingTex(formula(r"$\mathbf{r}(t) = \mathbf{o} + t\,\boldsymbol{\omega}, \quad t > 0$"),
                                    formula(r"$t^{*} = \min_i \; t_i(\mathbf{o}, \boldsymbol{\omega}), \qquad "
                                            r"C = A_L N_L + A_R N_R$")),
            sx.FadeOut(note("one ray through each pixel, from the eye o in direction ω")),
            sx.FadeIn(note("boxes in boxes: a ray tests a few dozen, not every triangle (surface area heuristic)")),
            duration=1.3)
    sx.wait(1.2)
    sx.play(sx.FadeOut(bvh_boxes(2)), sx.FadeOut(bvh_boxes(1)), sx.FadeOut(bvh_boxes(0)), duration=0.6)

    # 3 · light and shadow
    sx.play(sx.FadeOut(heading(2, "The nearest hit")), duration=0.35)
    sx.play(sx.FadeIn(heading(3, "Light, and its soft shadow")), sx.FadeOut(steps(1)), sx.FadeIn(steps(2)), duration=0.6, label="3 light")
    sx.play(sx.Create(shadow_rays), duration=0.8)
    sx.play(sx.PassingFlash(shadow_rays, color="#FFFFFF", width=3, length=0.3), duration=0.8)
    sx.play(sx.FadeIn(penumbra), duration=0.9)
    sx.play(sx.TransformMatchingTex(formula(r"$t^{*} = \min_i \; t_i(\mathbf{o}, \boldsymbol{\omega}), \qquad "
                                            r"C = A_L N_L + A_R N_R$"),
                                    formula(r"$L \mathrel{+}= \boldsymbol{\beta}\, f\, \langle \mathbf{n}, "
                                            r"\boldsymbol{\omega}_\ell \rangle\, E_\ell\, T_\ell$")),
            sx.FadeOut(note("boxes in boxes: a ray tests a few dozen, not every triangle (surface area heuristic)")),
            sx.FadeIn(note("a shadow ray to a random point of the light's disc: partly hidden, a soft edge")),
            duration=1.3)
    sx.wait(1.2)

    # 4 · bounces
    sx.play(sx.FadeOut(heading(3, "Light, and its soft shadow")), duration=0.35)
    sx.play(sx.FadeIn(heading(4, "Bounces")), sx.FadeOut(steps(2)), sx.FadeIn(steps(3)), sx.FadeOut(shadow_rays), duration=0.6, label="4 bounces")
    sx.play(sx.Grow(lobe, about=P_HIT), duration=0.9)
    sx.play(sx.GrowArrow(bounce), duration=0.9)
    sx.play(sx.TransformMatchingTex(formula(r"$L \mathrel{+}= \boldsymbol{\beta}\, f\, \langle \mathbf{n}, "
                                            r"\boldsymbol{\omega}_\ell \rangle\, E_\ell\, T_\ell$"),
                                    formula(r"$L_o = \int_\Omega f\, L_i \,\langle \mathbf{n}, \boldsymbol{\omega}_i "
                                            r"\rangle \, d\boldsymbol{\omega}_i$")),
            sx.FadeOut(note("a shadow ray to a random point of the light's disc: partly hidden, a soft edge")),
            sx.FadeIn(note("all the light arriving, weighed by how the surface scatters it")),
            duration=1.3)
    sx.wait(0.8)
    sx.play(sx.TransformMatchingTex(formula(r"$L_o = \int_\Omega f\, L_i \,\langle \mathbf{n}, \boldsymbol{\omega}_i "
                                            r"\rangle \, d\boldsymbol{\omega}_i$"),
                                    formula(r"$L_o \approx \frac{1}{N}\sum_{k=1}^{N} \frac{f\, L_i \,\langle "
                                            r"\mathbf{n}, \boldsymbol{\omega}_k \rangle}{p(\boldsymbol{\omega}_k)}$")),
            sx.FadeOut(note("all the light arriving, weighed by how the surface scatters it")),
            sx.FadeIn(note("estimated with random directions: one per bounce, many per pixel")),
            duration=1.4)
    sx.wait(1.2)

    # 5 · glass and water
    sx.play(sx.FadeOut(heading(4, "Bounces")), duration=0.35)
    sx.play(sx.FadeIn(heading(5, "Glass and water bend the light")), sx.FadeOut(steps(3)), sx.FadeIn(steps(4)), sx.FadeOut(lobe), sx.FadeOut(bounce), sx.FadeOut(ray1),
            sx.FadeOut(hit_point), sx.FadeOut(normal_arrow), sx.FadeOut(penumbra),
            sx.FadeOut(pixel_marker(0.690, 0.735)), duration=0.8, label="5 glass")
    sx.play(sx.GrowArrow(ray2), sx.FadeIn(pixel_marker(0.362, 0.520)), duration=1.0)
    sx.play(sx.Create(refracted), duration=1.4)
    sx.play(sx.FadeIn(angles), sx.GrowArrow(fresnel), duration=0.8)
    sx.play(sx.TransformMatchingTex(formula(r"$L_o \approx \frac{1}{N}\sum_{k=1}^{N} \frac{f\, L_i \,\langle "
                                            r"\mathbf{n}, \boldsymbol{\omega}_k \rangle}{p(\boldsymbol{\omega}_k)}$"),
                                    formula(r"$\eta_1 \sin\theta_1 = \eta_2 \sin\theta_2, \qquad T = e^{-\sigma d}$")),
            sx.FadeOut(note("estimated with random directions: one per bounce, many per pixel")),
            sx.FadeIn(note("η = 1.5 for glass, 1.333 for water; F reflects, the rest refracts and takes the tint")),
            duration=1.3)
    sx.wait(1.4)

    # 6 · many samples
    sx.play(sx.FadeOut(heading(5, "Glass and water bend the light")), duration=0.35)
    sx.play(sx.FadeIn(heading(6, "Many samples")), sx.FadeOut(steps(4)), sx.FadeIn(steps(5)), sx.FadeOut(pixel_marker(0.362, 0.520)),
            sx.CrossFade(picture(hero), picture(prog[1])), sx.FadeIn(counter(1)), sx.FadeIn(noise_plot(0)),
            duration=0.9, label="6 samples")
    sx.play(sx.TransformMatchingTex(formula(r"$\eta_1 \sin\theta_1 = \eta_2 \sin\theta_2, \qquad T = e^{-\sigma d}$"),
                                    formula(r"$\bar{L}_N = \frac{1}{N}\sum_{k=1}^{N} L_k, \qquad "
                                            r"\sigma_N = \frac{\sigma_1}{\sqrt{N}}$")),
            sx.FadeOut(note("η = 1.5 for glass, 1.333 for water; F reflects, the rest refracts and takes the tint")),
            sx.FadeIn(note("each pixel averages its samples: four times as many, half the noise")),
            duration=1.2)
    for i, n in enumerate([4, 16, 64, 256], start=1):
        prev = [1, 4, 16, 64][i - 1]
        sx.play(sx.CrossFade(picture(prog[prev]), picture(prog[n])), sx.CrossFade(counter(prev), counter(n)),
                sx.CrossFade(noise_plot(i - 1), noise_plot(i)), duration=0.9)
        sx.wait(0.5)

    # 7 · denoising
    sx.play(sx.FadeOut(heading(6, "Many samples")), duration=0.35)
    sx.play(sx.FadeIn(heading(7, "Denoising")), sx.FadeOut(steps(5)), sx.FadeIn(steps(6)), sx.FadeOut(counter(256)), sx.FadeOut(noise_plot(4)),
            sx.CrossFade(picture(prog[256]), wipe(prog[4], dn4, 1.0)), duration=0.9, label="7 denoise")
    u = sx.Value(1.0)
    sx.remove(wipe(prog[4], dn4, 1.0))
    sx.add(lambda: wipe(prog[4], dn4, u())())
    sx.play(sx.TransformMatchingTex(formula(r"$\bar{L}_N = \frac{1}{N}\sum_{k=1}^{N} L_k, \qquad "
                                            r"\sigma_N = \frac{\sigma_1}{\sqrt{N}}$"),
                                    formula(r"$E_p' = \frac{\sum_q h_q\, w_n w_z w_a w_l\, E_q}"
                                            r"{\sum_q h_q\, w_n w_z w_a w_l}$")),
            sx.FadeOut(note("each pixel averages its samples: four times as many, half the noise")),
            sx.FadeIn(note("4 samples, smoothed along surfaces but never across edges (À-trous wavelets)")),
            duration=1.2)
    sx.play(u.to(0.5), duration=1.6)
    sx.wait(1.0)
    sx.play(u.to(0.0), duration=1.2)
    sx.wait(1.0)

    # the finished picture
    sx.play(sx.FadeIn(full), duration=1.2, label="finale")
    end = lambda: (sx.rect(0, H - 110, W, 110, fill="#000000", stroke=None, opacity=45),  # noqa: E731
                   sx.tex(r"\texttt{sx.solids(\dots, render=\textquotedbl raytraced\textquotedbl)}", 56, H - 50, 22,
                          color="#FFFFFF"))
    sx.play(sx.FadeIn(end, shift=(0, 8)), duration=0.9)
    sx.wait(2.5)
    return sx.Anim("raytracing", W, H, fps=30)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("renders")
    ap.add_argument("--mp4")
    ap.add_argument("--webp")
    ap.add_argument("--workers", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    a = ap.parse_args()
    anim = build(a.renders)
    if a.mp4:
        print(anim.mp4(a.mp4, scale=1.5, bg=BG, workers=a.workers))
    if a.webp:
        print(anim.webp(a.webp, scale=0.75, bg=BG, workers=a.workers, quality=72))
    if not (a.mp4 or a.webp):
        anim.preview()
