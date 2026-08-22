"""The README's figures, drawn with Jonziér: python examples/readme_figures.py [out_dir] (default docs/images).

Every image in the README comes from this script: vector PDFs written by the engine, rasterized with pdftoppm
(and the animation encoded with ffmpeg).
"""
import base64
import math
import os
import shutil
import subprocess
import sys
import tempfile

import numpy as np

from jonzier import Session
from jonzier import draw as jz

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(ROOT, "docs", "images")
NAVY, VIOLET, MINT, SKY, MUTED = "#0500b5", "#6b67ee", "#2fbf8f", "#A9C6DD", jz.MUTED
BLUES = [(0, "#F4F3FF"), (0.45, "#A9A6F5"), (0.75, "#6b67ee"), (1, "#0500b5")]
DPI = 220


def png(name, dpi=DPI):
    """Rasterize OUT_TMP/name.pdf to OUT/name.png."""
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", os.path.join(jz.OUT, f"{name}.pdf"),
                    os.path.join(OUT, name)], check=True)
    print("  ", os.path.join(OUT, f"{name}.png"))


# ---------------------------------------------------------------- plots and LaTeX labels
def plot():
    x = np.linspace(0, 4 * np.pi, 400)
    P = jz.Plot(46, 26, 250, 140, (0, 4 * np.pi), (-1.25, 1.25))
    P.frame(xt=[(k * np.pi, s) for k, s in enumerate(["$0$", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"])],
            yt="auto", xl="$t$", yl="$u(t)$")
    env = np.exp(-x / 8)
    P.area(x, -env, env, SKY, 45)
    P.line(x, env * np.cos(2 * x), NAVY, 1.4)
    P.line(x, env, VIOLET, 0.9, dash=[3, 2])
    k = np.arange(0, 13)
    P.dots(k, np.exp(-k / 8) * np.cos(2 * k), 1.8, MINT)
    P.text(r"$u = e^{-t/8}\cos 2t$", 2.2 * np.pi, 0.86, 7.5, NAVY)
    jz.legend([("solution", NAVY, "line"), (r"envelope $e^{-t/8}$", VIOLET, "dash"), ("samples", MINT, "dot"),
               ("band", SKY, "box")], 330, 50, 6.8, gap=14)
    Q = jz.Plot(330, 116, 90, 50, (-2, 2), (-2, 2))
    X, Y = np.meshgrid(np.linspace(-2, 2, 120), np.linspace(-2, 2, 120))
    Q.heat(np.sin(X * Y) * np.exp(-(X**2 + Y**2) / 3), -0.6, 0.6, jz.DIV)
    jz.tex(r"$\sin(xy)\,e^{-|x|^2/3}$", 375, 180, 6.5, MUTED, "center")


# ---------------------------------------------------------------- charts
def charts():
    P = jz.Plot(40, 30, 200, 120, (-0.6, 3.6), (0, 10))
    P.frame(xt=[(k, rf"$\mathrm{{M}}_{k}$") for k in range(4)], yt="auto", grid="y", yl="time / s")
    P.bars(range(4), [3.2, 7.5, 9.9, 1.25], group=(0, 2), col=NAVY)
    P.bars(range(4), [2.0, 5.5, 8.1, 0.4], group=(1, 2), col=VIOLET)
    jz.legend([("before", NAVY, "box"), ("after", VIOLET, "box")], 175, 30, 6.5, row=True)
    Q = jz.Plot(300, 30, 130, 120, (-2, 2), (-2, 2))
    Q.frame(xt="auto", yt="auto", box=True)
    X, Y = np.meshgrid(np.linspace(-1.8, 1.8, 10), np.linspace(-1.8, 1.8, 10))
    Q.quiver(X, Y, -Y - 0.3 * X, X - 0.3 * Y, col=NAVY)
    R = jz.Plot(40, 205, 150, 110, (0, 5), (0, 4))
    M = np.random.default_rng(1).random((4, 5)) * 10
    R.cells(M, 0, 10, BLUES, fmt="{:.1f}", gap=1)
    jz.colorbar(200, 205, 8, 110, 0, 10, BLUES, label="$v$")
    B = jz.Broken(300, 205, 130, 110, (-0.6, 3.6), [(0, 10), (90, 110)], ratios=[2, 1])
    B.frame(xt=[(k, f"${k}$") for k in range(4)], yl="count")
    B.bars(range(4), [4, 8.5, 102, 6], col=MINT)


# ---------------------------------------------------------------- 3D
GX, GY = np.meshgrid(np.linspace(-2, 2, 56), np.linspace(-2, 2, 56))


def bump(t=0.0):
    return 0.55 + 0.45 * np.exp(-(GX**2 + GY**2)) * np.cos(2 * np.pi * t) + 0.12 * np.sin(2 * GX) * np.cos(GY)


def surface_panel(S, Z):
    S.floor()
    S.surface(GX, GY, Z, stops=BLUES, zlim=(-0.4, 1.2))
    S.place()
    S.mesh(GX, GY, Z, every=(5, 5), col="#FFFFFF", w=0.3)
    s = np.linspace(-2, 2, 240)
    S.lines([(s, 0 * s, np.interp(s, GX[0], Z[28]))], MINT, 1.5)
    S.axes_labels("$x$", "$y$", "$u$")


def surface():
    surface_panel(jz.Scene3D(260, 200, -55, 28, ((-2, 2), (-2, 2), (0, 1.2))), bump())
    surface_panel(jz.Scene3D(200, 200, 35, 50, ((-2, 2), (-2, 2), (0, 1.2)), ox=250), bump(0.5))


def orbit_scene(t):
    S = jz.Scene3D(300, 220, camera=jz.orbit(t, az0=-55, el=28, bob=6), box=((-2, 2), (-2, 2), (0, 1.2)),
                   fit="sphere", res=2.0)
    surface_panel(S, bump(t))


# ---------------------------------------------------------------- the engine's vector features
def vector():
    s = jz.session()
    W, H = 560, 200
    # Pathfinder: a Venn diagram, the lens cut out exactly
    a = jz.circle(70, 100, 46, fill=SKY, stroke=None).id
    b = jz.circle(122, 100, 46, fill="#C9C7FA", stroke=None).id
    c1 = jz.circle(70, 100, 46, fill=NAVY, stroke=None).id
    c2 = jz.circle(122, 100, 46, fill=NAVY, stroke=None).id
    s.ex("select.set", ids=[c1, c2])
    s.ex("object.pathfinder.intersect")
    s.ex("paint.setFill", gradient={"kind": "linear", "angle": 90, "stops": [{"offset": 0, "color": VIOLET},
                                                                             {"offset": 1, "color": NAVY}]})
    for ids in ([a], [b]):
        s.ex("select.set", ids=ids)
        s.ex("paint.setStroke", color="#FFFFFF")
    jz.tex(r"$A\cap B$", 96, 186, 8, MUTED, "center")
    # live radial Repeat of one petal
    petal = jz.poly([[230, 100], [238, 86], [230, 68], [222, 86]], True, fill=VIOLET, stroke=None, opacity=75).id
    s.ex("select.set", ids=[petal])
    s.ex("object.repeat.radial", instances=12, radius=34)
    jz.circle(230, 100, 7, fill=MINT, stroke=None)
    jz.tex(r"radial Repeat", 230, 186, 8, MUTED, "center")
    # live Blend between two curves
    t = np.linspace(0, 1, 60)
    c_a = jz.poly(np.c_[300 + 110 * t, 140 - 30 * np.sin(np.pi * t)], stroke=NAVY, width=1.6, fill=None).id
    c_b = jz.poly(np.c_[300 + 110 * t, 70 + 30 * np.sin(2 * np.pi * t)], stroke=MINT, width=1.6, fill=None).id
    s.ex("object.blend.make", ids=[c_a, c_b], steps=12)
    jz.tex(r"Blend, 12 steps", 355, 186, 8, MUTED, "center")
    # Envelope warp of a striped flag, with a live drop shadow
    stripes = [[[445, 62 + 14 * k], [555, 62 + 14 * k], [555, 69 + 14 * k], [445, 69 + 14 * k]] for k in range(6)]
    flag = jz.multi(stripes, closed=True, fill=NAVY, stroke=None).id
    s.ex("select.set", ids=[flag])
    s.ex("object.envelope.makeWithWarp", style="flag", bend=40)
    s.ex("effect.apply", effect="stylize.dropShadow", params={"opacity": 35, "blur": 3, "x": 2, "y": 3})
    jz.tex(r"Envelope + Drop Shadow", 500, 186, 8, MUTED, "center")
    s.ex("select.none")


# ---------------------------------------------------------------- light and dark from one palette
def themes():
    for k, (bg, ink, cols) in enumerate([("#FFFFFF", jz.INK, (NAVY, VIOLET, MINT)),
                                         ("#14131C", "#EDEBF5", ("#8C89FF", "#B8B5FF", "#5FE0B4"))]):
        ox = 250 * k
        jz.rect(ox, 0, 250, 150, fill=bg, stroke=None)
        x = np.linspace(0, 1, 200)
        P = jz.Plot(ox + 34, 20, 190, 100, (0, 1), (0, 1))
        jz.multi([[[P.X(v), 20], [P.X(v), 120]] for v in (0.25, 0.5, 0.75)], stroke="#3A3848" if k else jz.HAIR,
                 width=0.4, fill=None)
        jz.poly([[P.x0, P.y0], [P.x0, P.y0 + P.h], [P.x0 + P.w, P.y0 + P.h]], stroke=ink, width=0.6, fill=None)
        for c, f in zip(cols, (x**2, np.sqrt(x), 0.5 + 0.4 * np.sin(6 * x))):
            P.line(x, f, c, 1.4)
        jz.tex("light" if k == 0 else "dark", ox + 40, 138, 7, ink)


def main():
    os.makedirs(OUT, exist_ok=True)
    tmp = tempfile.mkdtemp()
    jz.OUT, jz.QUIET, jz.INCREMENTAL = tmp, True, False
    print("figures →", OUT)
    for name, W, H, fn in [("fig-plot", 440, 200, plot), ("fig-charts", 460, 335, charts),
                           ("fig-surface", 460, 200, surface), ("fig-vector", 560, 200, vector),
                           ("fig-themes", 500, 150, themes)]:
        issues = jz.single(name, W, H, fn, check=True)
        png(name)
    # an orbit: 48 frames → GIF
    a = jz.Anim("orbit", 300, 220, orbit_scene, duration=4, fps=12)
    mp4 = a.mp4(os.path.join(tmp, "orbit.mp4"), scale=1.6, workers=4)
    gif = os.path.join(OUT, "fig-orbit.gif")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", mp4, "-vf",
                    "fps=12,split[a][b];[a]palettegen=max_colors=96[p];[b][p]paletteuse=dither=bayer:bayer_scale=4",
                    "-loop", "0", gif], check=True)
    print("  ", gif)
    shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
