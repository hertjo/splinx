"""The README's tour of the math pack (``splinx.math``): five panels playing at once, each a few lines of the pack.

    python examples/readme_math.py [out_dir]            (default docs/images; writes readme-math.webp)
    python examples/readme_math.py --sheet [out_dir]    (a contact sheet of six frames, readme-math-sheet.png)

The panels:

- the Riemann sphere: the domain colouring of f(z) = (z² − 1)/(z² + 1) rises from the plane onto the sphere along
  the rays of the stereographic chart, then a loxodromic Möbius flow spirals from −1 to 1 while the sphere turns
  (``sm.RiemannSphere``, ``sm.LiftToSphere``, ``sm.MobiusFlow``);
- a conformal grid under z ↦ z² and z ↦ 1/z, right angles kept everywhere but at the critical point
  (``sm.ConformalGrid``);
- the pullback of a square grid by the fold map F(x, y) = (x, y³ − (1 − x²) y), cells shaded by the sign of det DF
  and the fold det DF = 0 in ink (``mf.PullbackGrid``);
- a torus coloured by its Gaussian curvature K (positive outside, negative inside), tumbling, with Gauss–Bonnet
  computed from the same surface (``mf.ParamSurface``, ``mf.gauss_curvature``, ``mf.total_curvature``);
- flow matching from a Gaussian to a ring of eight Gaussians over its density bands (``sp.FlowMatching``,
  ``sp.FlowPaths``, ``sp.density``).

Every panel is its own :class:`~splinx.anim.Sequence` (``play`` / ``wait`` as in the pack's examples); the frame
draws each at the same moment. Run from the app's Script panel it plays on the timeline instead.
"""
import multiprocessing as mp
import os
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf
import splinx.math.prob as sp

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
OUT = os.path.abspath(ARGS[0]) if ARGS else os.path.join(ROOT, "docs", "images")
W, H, FPS, SCALE, DURATION = 960, 540, 24, 4 / 3, 14.0

# The Splinx palette: night, navy, violet, sky, lavender, paper.
NIGHT, NAVY, VIOLET, SKY, LAV, PAPER = "#14122B", "#0500B5", "#6B67EE", "#5FD3F7", "#C9C6FF", "#F4F3FB"
PANEL, EDGE, MUTED = "#1C1940", "#2F2B66", "#9C9AE8"
sm.math_theme(bg=PANEL, ink=PAPER, sky=SKY, pos=SKY, i=SKY, eigen=SKY, violet=VIOLET, neg=VIOLET, j=VIOLET,
              lilac=LAV, k=LAV, deep=NAVY, panel=PANEL, grid="#2A2760", major="#423E8F", ghost="#2A2866")

MARGIN, GAP, CAP = 14, 12, 40
HERO = (MARGIN, MARGIN, 404, H - 2 * MARGIN)
_cw = (W - 2 * MARGIN - HERO[2] - 2 * GAP) / 2
_rh = (H - 2 * MARGIN - GAP) / 2
_cx = MARGIN + HERO[2] + GAP
BOXES = [HERO,
         (_cx, MARGIN, _cw, _rh), (_cx + _cw + GAP, MARGIN, _cw, _rh),
         (_cx, MARGIN + _rh + GAP, _cw, _rh), (_cx + _cw + GAP, MARGIN + _rh + GAP, _cw, _rh)]


def art(box):
    """The drawing area of a panel: the box less its caption row."""
    x, y, w, h = box
    return x + 6, y + 6, w - 12, h - CAP - 8


# ---------------------------------------------------------------- the Riemann sphere
def riemann():
    x, y, w, h = art(BOXES[0])
    f = lambda z: (z * z - 1) / (z * z + 1)  # noqa: E731
    R = sm.RiemannSphere(x, y, w, h, f=f, az=-90, el=90, lift=0.0, unit=138, grid=True, grid_opacity=35,
                         plane_extent=1.38, modulus="lines", strength=0.35)
    flow = sm.MobiusFlow(R, a=-1, b=1, kind="loxodromic", n=150, color=PAPER)
    on = sx.Value(0.0)
    seq = sx.Sequence()
    seq.add(R, lambda: flow() if on() > 0.5 else None)
    seq.wait(0.8)
    seq.play(R.turn(az=-62, el=26), duration=2.2, ease="in_out")
    seq.play(sm.LiftToSphere(R), duration=3.2, ease="in_out")
    seq.play(on.set(1.0), duration=0)
    seq.play(flow.run(3.2), R.turn(az=10, el=20), duration=DURATION - 6.2, ease="linear")
    return seq


# ---------------------------------------------------------------- a conformal grid
def conformal():
    x, y, w, h = art(BOXES[1])
    s = h / 2.4
    P = sx.Plot(x, y, w, h, (-w / s / 2, w / s / 2), (-1.2, 1.2))
    G = sm.ConformalGrid(P, domain=(-3.0, -2.0, 3.0, 2.0), step=0.5, marks=[0, 0.5 + 0.5j, -1 + 0.5j])
    seq = sx.Sequence()
    seq.add(G)
    seq.wait(0.8)
    seq.play(G.to(lambda z: z ** 2, path=sm.power_path(2)), duration=3.0, ease="in_out")
    seq.wait(1.0)
    seq.play(G.reset(), duration=1.4, ease="in_out")
    seq.play(G.to(lambda z: 1 / z), duration=3.0, ease="in_out")
    seq.wait(1.4)
    seq.play(G.reset(), duration=1.4, ease="in_out")
    return seq


# ---------------------------------------------------------------- a pullback with a fold
def pullback():
    x, y, w, h = art(BOXES[3])
    s = h / 3.2
    P = sx.Plot(x, y, w, h, (-w / s / 2, w / s / 2), (-1.6, 1.6))
    F = lambda x, y: (x, y ** 3 - (1 - x * x) * y)  # noqa: E731
    grid = mf.PullbackGrid(P, F, n=14)
    seq = sx.Sequence()
    seq.add(grid)
    seq.wait(1.6)
    seq.play(grid.to(1.0), duration=3.6, ease="in_out")
    seq.wait(3.0)
    seq.play(grid.to(0.0), duration=3.6, ease="in_out")
    return seq


# ---------------------------------------------------------------- curvature of a torus
TORUS = mf.ParamSurface.torus(1.0, 0.42)
_U, _V = TORUS.params(150, 64)
_X, _Y, _Z = TORUS(_U, _V)
_K = mf.gauss_curvature(TORUS, _U, _V)
_k = np.where(_K > 0, _K / _K.max(), _K / -_K.min())   # each sign scaled to its own extreme
_pos, _neg, _mid = (np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float) for c in (SKY, NAVY, LAV))
_a = np.abs(_k)[..., None] ** 0.6
_COL = np.where(_k[..., None] > 0, _mid + (_pos - _mid) * _a, _mid + (_neg - _mid) * _a)
_w = np.linspace(0, 2 * np.pi, 200)
PARABOLIC = [TORUS(_w, 0 * _w + v) for v in (np.pi / 2, 3 * np.pi / 2)]   # K = 0: the top and bottom circles
TOTAL_K = mf.total_curvature(TORUS)


def _tilt(X, Y, Z, phi):
    """The torus turned by ``phi`` about the x axis (it tumbles; turning about its own axis would not show)."""
    c, s = np.cos(phi), np.sin(phi)
    return X, c * Y - s * Z, s * Y + c * Z


def curvature():
    x, y, w, h = art(BOXES[2])
    phi = sx.Value(0.0)

    def draw():
        S = sx.Scene3D(w, h, az=-50, el=24, box=((-1.5, 1.5),) * 3, aspect=(1, 1, 1), zoom=1.25, ox=x, oy=y)
        S.surface(*_tilt(_X, _Y, _Z, phi()), colors=_COL, shade=0.45, smooth=(1, 1))
        S.place("torus")
        S.lines([_tilt(*c, phi()) for c in PARABOLIC], PAPER, w=1.1)
    seq = sx.Sequence()
    seq.add(draw)
    seq.play(phi.to(2 * np.pi), duration=DURATION, ease="linear")
    return seq


# ---------------------------------------------------------------- flow matching
RING = sp.GMM.ring(8, 2.0, 0.2)
_X0 = sp.substream(3, "x0").standard_normal((420, 2))
PATHS = sp.FlowMatching(RING).flow(_X0, 80)


def transport():
    x, y, w, h = art(BOXES[4])
    s = h / 6.4
    P = sx.Plot(x, y, w, h, (-w / s / 2, w / s / 2), (-3.2, 3.2))
    view = sp.FlowPaths(P, PATHS, show=50, r=1.0)
    seq = sx.Sequence()
    seq.add(lambda: sp.density(P, RING, levels=7), view)
    seq.wait(1.2)
    seq.play(view.run(1.0), duration=5.0, ease="in_out")
    seq.wait(1.6)
    seq.play(view.run(0.0), duration=5.0, ease="in_out")
    return seq


PANELS = [
    (riemann, r"Riemann sphere", r"\frac{z^2-1}{z^2+1}\ \text{on}\ \hat{\mathbb C}", "sm.RiemannSphere"),
    (conformal, r"Conformal maps", r"z\mapsto z^2,\ 1/z", "sm.ConformalGrid"),
    (curvature, r"Gauss curvature", r"\textstyle\int_{T^2} K\,dA = %.3f = 2\pi\chi(T^2)" % abs(TOTAL_K),
     "mf.gauss_curvature"),
    (pullback, r"Pullback by a fold", r"\det DF = 0", "mf.PullbackGrid"),
    (transport, r"Flow matching", r"\mathcal N(0, I)\to\textstyle\sum_k \frac18\mathcal N(\mu_k,\sigma^2)",
     "sp.FlowMatching"),
]
SEQS = None


def frame_of(box, title, formula, name):
    x, y, w, h = box
    sx.rect(x, y, w, h, radius=10, fill=PANEL, stroke=EDGE, width=1)
    base = y + h - 26
    sx.tex(rf"\textsf{{\textbf{{{title}}}}}", x + 12, base, 10, PAPER)
    sx.tex(rf"\texttt{{{name.replace('_', r'\_')}}}", x + w - 12, base, 7.5, MUTED, anchor="right")
    sx.tex(f"${formula}$", x + 12, y + h - 11, 8.5, LAV)


def scene(u):
    global SEQS
    if SEQS is None:
        SEQS = [p[0]() for p in PANELS]
        for s in SEQS:
            s.size = (W, H)
    T = u * DURATION
    sx.rect(0, 0, W, H, fill=NIGHT, stroke=None)
    for (_, title, formula, name), box, seq in zip(PANELS, BOXES, SEQS):
        frame_of(box, title, formula, name)
        seq.at(min(T, seq.duration - 1e-6))


ANIM = sx.Anim("readme-math", W, H, scene, duration=DURATION, fps=FPS)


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


def _frames(ks, folder, n):
    global _JOB
    _JOB = (n, folder)
    workers = max(1, min(6, os.cpu_count() or 1, len(ks)))
    with mp.get_context("fork").Pool(workers) as pool:
        pool.map(_render, [ks[i::workers] for i in range(workers)])
    _JOB = None


def sheet():
    """Six frames on one PNG, to look at before rendering the whole animation."""
    n = ANIM.n_frames()
    ks = [1 + round(f * (n - 1)) for f in (0.0, 0.18, 0.33, 0.5, 0.72, 0.92)]
    with tempfile.TemporaryDirectory() as tmp:
        _frames(ks, tmp, n)
        ims = [Image.open(os.path.join(tmp, f"f-{k:05d}.png")).convert("RGB") for k in ks]
        w, h = ims[0].size
        out = Image.new("RGB", (2 * w, 3 * h), "white")
        for i, im in enumerate(ims):
            out.paste(im, ((i % 2) * w, (i // 2) * h))
        path = os.path.join(OUT, "readme-math-sheet.png")
        out.save(path)
    print(f"wrote {path}")


def main():
    for tool in ("cwebp", "webpmux"):
        if not shutil.which(tool):
            sys.exit(f"needs {tool}")
    n = ANIM.n_frames()
    os.makedirs(OUT, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        _frames(list(range(1, n + 1)), tmp, n)
        cmd = ["webpmux"]
        for k in range(1, n + 1):
            f = os.path.join(tmp, f"f-{k:05d}.png")
            w = f[:-4] + ".webp"
            Image.open(f).convert("RGB").save(f)  # opaque: no alpha channel in the WebP
            subprocess.run(["cwebp", "-quiet", "-q", "55", "-m", "6", f, "-o", w], check=True)
            cmd += ["-frame", w, f"+{round(1000 / FPS)}+0+0+0-b"]
        out = os.path.join(OUT, "readme-math.webp")
        subprocess.run(cmd + ["-loop", "0", "-o", out], check=True)
    print(f"wrote {out} ({os.path.getsize(out) / 1e6:.1f} MB, {n} frames, {n / FPS:.1f} s)")


if __name__ == "__main__":
    if sx.live():
        ANIM.preview()
    elif "--sheet" in sys.argv:
        sheet()
    else:
        main()
