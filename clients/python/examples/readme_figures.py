"""The README's figures, drawn with Jonziér: python examples/readme_figures.py [out_dir] (default docs/images).

Every image in the README comes from this script: vector PDFs written by the engine, rasterized with pdftoppm
(and the animation encoded as an animated WebP with img2webp).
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
    P = jz.Plot(46, 36, 250, 132, (0, 4 * np.pi), (-1.25, 1.25))
    panel("a", r"Damped oscillator $u'' + \tfrac14 u' + 4u = 0$", 18, 14)
    axes(P, [(k * np.pi, s) for k, s in enumerate(["$0$", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"])],
         jz.nice_ticks(-1, 1, 4), xl="$t$", yl="$u$")
    env = np.exp(-x / 8)
    P.area(x, -env, env, LAV, 35)
    P.line(x, env * np.cos(2 * x), BLUE, 1.4)
    P.line(x, env, DEEP, 0.7, dash=[2.5, 2])
    k = np.arange(0, 13)
    P.dots(k, np.exp(-k / 8) * np.cos(2 * k), 1.8, MINT)
    P.text(r"$u \approx e^{-t/8}\cos 2t$", 2.2 * np.pi, 0.86, 7.2, BLUE)
    jz.legend([("solution", BLUE, "line"), (r"envelope $e^{-t/8}$", DEEP, "dash"), ("samples", MINT, "dot"),
               ("amplitude band", LAV, "box")], 330, 50, 6.5, gap=14)
    Q = jz.Plot(330, 116, 90, 50, (-2, 2), (-2, 2))
    X, Y = np.meshgrid(np.linspace(-2, 2, 120), np.linspace(-2, 2, 120))
    Q.heat(np.sin(X * Y) * np.exp(-(X**2 + Y**2) / 3), -0.6, 0.6, CORR)
    jz.tex(r"$\sin(xy)\,e^{-|x|^2/3}$", 375, 180, 6.2, GREY, "center")


# ---------------------------------------------------------------- charts
DEEP, BLUE, LAV, GREY = "#1B2A4A", "#3B5BDB", "#B9C3F7", "#9AA3B2"
SPEED = [(0, "#F7F8FC"), (0.5, "#DCE2FB"), (1, "#9FB0F2")]
CORR = [(0, "#3B5BDB"), (0.5, "#F7F8FC"), (1, "#2FBF8F")]


def panel(letter, title, x, y):
    jz.tex(rf"\textbf{{{letter}}}", x, y, 8.5, jz.INK)
    jz.tex(title, x + 11, y, 8, jz.INK)


def axes(P, xt=(), yt=(), xl=None, yl=None, size=6.2):
    """A quiet frame: hairline y grid, a baseline, muted tick labels, no left spine."""
    jz.multi([[[P.x0, P.Y(v)], [P.x0 + P.w, P.Y(v)]] for v, _ in yt], stroke="#E6E8EF", width=0.45, fill=None)
    jz.poly([[P.x0, P.y0 + P.h], [P.x0 + P.w, P.y0 + P.h]], stroke=DEEP, width=0.6, fill=None)
    for v, lab in yt:
        jz.tex(lab, P.x0 - 4, float(P.Y(v)), size, GREY, "right", valign="middle")
    for v, lab in xt:
        jz.tex(lab, float(P.X(v)), P.y0 + P.h + 4, size, GREY, "center", valign="top")
    if yl:
        jz.tex(yl, P.x0 - 4, P.y0 - 8, size, GREY, "right")
    if xl:
        jz.tex(xl, P.x0 + P.w, P.y0 + P.h + 15, size, GREY, "right", valign="top")


def charts():
    # a: grouped bars with value labels
    panel("a", "Wall-clock time per solver", 18, 22)
    P = jz.Plot(48, 46, 196, 112, (-0.55, 3.55), (0, 12))
    axes(P, [(k, s) for k, s in enumerate(["Euler", "RK2", "RK4", "DOPRI5"])], jz.nice_ticks(0, 12, 4), yl="ms")
    P.bars(range(4), [3.1, 6.4, 10.8, 8.2], group=(0, 2), width=0.72, col=BLUE, size=5.6)
    P.bars(range(4), [1.4, 2.9, 5.1, 3.6], group=(1, 2), width=0.72, col=LAV, size=5.6)
    for k, (lab, col) in enumerate([("CPU", BLUE), ("GPU", LAV)]):
        jz.rect(196 + 30 * k, 33, 6, 6, fill=col, stroke=None)
        jz.tex(lab, 205 + 30 * k, 36, 6.2, jz.INK, valign="middle")
    # b: a vector field over its speed, with streamlines
    panel("b", r"Spiral sink $\dot x = Ax$", 286, 22)
    Q = jz.Plot(300, 40, 150, 120, (-2, 2), (-1.6, 1.6))
    fx = lambda x, y: (-y - 0.35 * x, x - 0.35 * y)
    X, Y = np.meshgrid(np.linspace(-2, 2, 160), np.linspace(-1.6, 1.6, 128))
    U, V = fx(X, Y)
    Q.heat(np.hypot(U, V), 0, 2.6, SPEED)
    Xa, Ya = np.meshgrid(np.linspace(-1.8, 1.8, 13), np.linspace(-1.4, 1.4, 10))
    Ua, Va = fx(Xa, Ya)
    Q.quiver(Xa, Ya, Ua, Va, col=DEEP, w=0.45, head=2.2)
    for x0, y0 in [(1.9, 1.5), (-1.9, -1.5), (1.9, -1.2)]:
        p, pts = np.array([x0, y0]), []
        for _ in range(900):
            pts.append(p.copy())
            k1 = np.array(fx(*p)); k2 = np.array(fx(*(p + 0.005 * k1)))
            p = p + 0.01 * k2
        pts = np.array(pts)
        Q.line(pts[:, 0], pts[:, 1], MINT, 1.3)
    jz.poly([[Q.x0, Q.y0], [Q.x0 + Q.w, Q.y0], [Q.x0 + Q.w, Q.y0 + Q.h], [Q.x0, Q.y0 + Q.h]], True,
            stroke=DEEP, width=0.5, fill=None)
    for v in (-2, 0, 2):
        jz.tex(f"${v}$", float(Q.X(v)), Q.y0 + Q.h + 4, 6.2, GREY, "center", valign="top")
    for v in (-1.5, 0, 1.5):
        jz.tex(f"${v:g}$", Q.x0 - 4, float(Q.Y(v)), 6.2, GREY, "right", valign="middle")
    jz.colorbar(Q.x0 + Q.w + 10, Q.y0, 5, Q.h, 0, 2.6, SPEED, ticks=[(0, "$0$"), (2.5, "$2.5$")], label=r"$|v|$",
                size=5.8)
    # c: a labelled correlation matrix
    panel("c", "Correlation of model errors", 18, 206)
    names = ["$u$", r"$\nabla u$", r"$\Delta u$", "$p$", r"$\omega$"]
    rng = np.random.default_rng(4)
    A = rng.normal(size=(5, 40)); A[1] += 0.9 * A[0]; A[2] += 0.7 * A[1]; A[4] -= 0.8 * A[3]
    C = np.corrcoef(A)
    R = jz.Plot(70, 226, 130, 112, (0, 5), (0, 5))
    R.cells(C[::-1], -1, 1, CORR, fmt=lambda v: f"${v:+.2f}$".replace("+", r"{+}"), size=5.2, gap=1.2)
    for k, nm in enumerate(names):
        jz.tex(nm, R.x0 - 5, R.y0 + (k + 0.5) * R.h / 5, 6.4, jz.INK, "right", valign="middle")
        jz.tex(nm, R.x0 + (k + 0.5) * R.w / 5, R.y0 + R.h + 4, 6.4, jz.INK, "center", valign="top")
    jz.colorbar(R.x0 + R.w + 10, R.y0, 5, R.h, -1, 1, CORR, ticks=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")],
                size=5.8)
    # d: a cut axis for one outlier
    panel("d", "Iterations to converge", 286, 206)
    B = jz.Broken(316, 226, 150, 112, (-0.55, 3.55), [(0, 40), (380, 420)], gap=7, ratios=[3, 1])
    for p in B.parts:
        yt = [(v, f"${v}$") for v in ((0, 20) if p.ya == 0 else (400,))]
        jz.multi([[[p.x0, p.Y(v)], [p.x0 + p.w, p.Y(v)]] for v, _ in yt], stroke="#E6E8EF", width=0.45, fill=None)
        for v, lab in yt:
            jz.tex(lab, p.x0 - 4, float(p.Y(v)), 6.2, GREY, "right", valign="middle")
    lo = B.parts[0]
    jz.poly([[lo.x0, lo.y0 + lo.h], [lo.x0 + lo.w, lo.y0 + lo.h]], stroke=DEEP, width=0.6, fill=None)
    for k, s in enumerate(["CG", "PCG", "Jacobi", "GMRES"]):
        jz.tex(s, float(lo.X(k)), lo.y0 + lo.h + 4, 6.2, GREY, "center", valign="top")
    B.bars(range(4), [13, 7, 402, 26], width=0.62, col=BLUE, size=5.6)
    hi = B.parts[1]
    for yy in (hi.y0 + hi.h, lo.y0):  # break marks on the cut
        jz.poly([[lo.x0 - 3, yy + 1.5], [lo.x0 + 3, yy - 1.5]], stroke=DEEP, width=0.6, fill=None)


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
                   fit="sphere", res=3.6)
    surface_panel(S, bump(t))


# ---------------------------------------------------------------- Gaussian splats
SPLAT_COLS = ["#3B5BDB", "#7048E8", "#2FBF8F"]


def _gmm(X, k, iters=80, seed=3):
    """A Gaussian mixture by EM (k-means++ start): weights (k,), means (k, 2), covariances (k, 2, 2), labels and
    the log-likelihood."""
    rng = np.random.default_rng(seed)
    mu = X[[rng.integers(len(X))]]
    while len(mu) < k:
        d = ((X[:, None] - mu[None]) ** 2).sum(-1).min(1)
        mu = np.r_[mu, X[[rng.choice(len(X), p=d / d.sum())]]]
    cov = np.stack([np.cov(X.T) / k] * k)
    w = np.full(k, 1 / k)
    for _ in range(iters):
        diff = X[:, None] - mu[None]
        inv = np.linalg.inv(cov)
        q = np.einsum("nki,kij,nkj->nk", diff, inv, diff)
        logp = np.log(w) - 0.5 * q - 0.5 * np.log(np.linalg.det(cov))
        R = np.exp(logp - logp.max(1, keepdims=True))
        R /= R.sum(1, keepdims=True)
        nk = R.sum(0)
        w, mu = nk / len(X), (R.T @ X) / nk[:, None]
        diff = X[:, None] - mu[None]
        cov = np.einsum("nk,nki,nkj->kij", R, diff, diff) / nk[:, None, None] + 1e-4 * np.eye(2)
    ll = float((logp.max(1) + np.log(np.exp(logp - logp.max(1, keepdims=True)).sum(1))).sum())
    return w, mu, cov, R.argmax(1), ll


def splat_figure():
    rng = np.random.default_rng(7)
    # a: two interleaved moons and a blob, fitted by 14 Gaussians drawn as vector contour stacks
    panel("a", "A Gaussian mixture as vector splats", 18, 20)
    n = 260
    t1, t2 = rng.uniform(0, np.pi, n), rng.uniform(0, np.pi, n)
    moon1 = np.c_[np.cos(t1), np.sin(t1)] + rng.normal(0, 0.09, (n, 2))
    moon2 = np.c_[1 - np.cos(t2), 0.45 - np.sin(t2)] + rng.normal(0, 0.09, (n, 2))
    blob = rng.normal([2.5, 0.8], [0.16, 0.2], (120, 2))
    X, label = np.r_[moon1, moon2, blob], np.r_[np.zeros(n, int), np.ones(n, int), np.full(120, 2)]
    w, mu, cov, comp, _ = max((_gmm(X, 14, seed=k) for k in range(8)), key=lambda f: f[-1])  # best of 8 starts
    group = np.array([np.bincount(label[comp == j], minlength=3).argmax() if (comp == j).any() else 0
                      for j in range(len(w))])
    P = jz.Plot(30, 34, 222, 170, (-1.35, 3.15), (-0.95, 1.3))
    sx, sy = P.w / (P.xb - P.xa), P.h / (P.yb - P.ya)
    A = np.diag([sx, -sy])  # data → pt (y up)
    jz.splats(P.P(mu[:, 0], mu[:, 1]), A @ cov @ A, [SPLAT_COLS[g] for g in group], 0.35 + 0.5 * w / w.max(),
              outline=True, outline_width=0.45, levels=8)
    jz.dots(P.P(X[:, 0], X[:, 1]), 0.55, DEEP, opacity=55)
    jz.dots(P.P(mu[:, 0], mu[:, 1]), 1.3, "#FFFFFF")
    jz.legend([("moon 1", SPLAT_COLS[0], "box"), ("moon 2", SPLAT_COLS[1], "box"), ("blob", SPLAT_COLS[2], "box")],
              40, 178, 6.2, gap=10)
    # b: anisotropic splats along a torus knot, stretched along its tangent, as a soft raster
    panel("b", "Splats on a torus knot, depth-sorted", 268, 20)
    S = jz.Scene3D(232, 196, -58, 30, ((-1.5, 1.5), (-1.5, 1.5), (-0.7, 0.7)), aspect=(1, 1, 0.5), ox=262, oy=26,
                   res=4.0, margin=4)
    S.floor(col="#E3E6EF", w=0.4)
    s = np.linspace(0, 2 * np.pi, 72, endpoint=False)
    p, q = 2, 3
    rr = 1.0 + 0.42 * np.cos(q * s)
    C = np.c_[rr * np.cos(p * s), rr * np.sin(p * s), 0.42 * np.sin(q * s)]
    T = np.gradient(C, axis=0)
    T /= np.linalg.norm(T, axis=1, keepdims=True)
    st, sn = 0.075, 0.042
    cov3 = sn**2 * np.eye(3) + (st**2 - sn**2) * T[:, :, None] * T[:, None, :]
    shadow = C * [1, 1, 0] + [0, 0, -0.7]
    S.splats(shadow, cov3 * [1, 1, 0.2] + 1e-6 * np.eye(3), "#1B2A4A", 0.10, style="soft", name="shadow")
    u = (np.cos(s) + 1) / 2
    cols = jz.cmap(u, 0, 1, [(0, "#3B5BDB"), (0.5, "#7048E8"), (1, "#2FBF8F")]).astype(float)
    _, _, depth = S.project_splats(C, cov3)
    fade = 0.35 * (depth.max() - depth) / np.ptp(depth)  # far splats lighter: a depth cue
    S.splats(C, cov3, cols + (255 - cols) * fade[:, None], 0.92, style="soft")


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
    for name, W, H, fn in [("fig-plot", 440, 200, plot), ("fig-charts", 500, 370, charts),
                           ("fig-surface", 460, 200, surface), ("fig-vector", 560, 200, vector),
                           ("fig-themes", 500, 150, themes), ("fig-splats", 500, 222, splat_figure)]:
        issues = jz.single(name, W, H, fn, check=True)
        png(name)
    # an orbit: 96 vector frames → a 1080 px animated WebP (full colour)
    a = jz.Anim("orbit", 300, 220, orbit_scene, duration=4, fps=24)
    jz.OUT = a.out = tmp
    a.frames(workers=8)
    pngs = []
    for k in range(1, a.n_frames() + 1):
        stem = os.path.join(tmp, f"orbit-{k}")
        subprocess.run(["pdftoppm", "-r", "259.2", "-png", "-singlefile", stem + ".pdf", stem], check=True)
        pngs += ["-d", "42", stem + ".png"]
    webp = os.path.join(OUT, "fig-orbit.webp")
    subprocess.run(["img2webp", "-loop", "0", "-lossy", "-q", "85", "-m", "6", *pngs, "-o", webp], check=True,
                   capture_output=True)
    print("  ", webp)
    shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
