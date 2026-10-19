"""The README's grid of packs: one tile per pack of the Python package, each with a small animation drawn by Splinx,
popping in one by one, and greyed tiles for packs to come.

    python examples/readme_packs.py [out_dir]          (default docs/images; writes readme-packs.webp)

Run from the app's Script panel it plays on the timeline instead. To add a tile, add one entry to TILES: a title,
the module, and a function drawing its animation into a box at time t (seconds since the tile appeared); None for
a pack still to come.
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
BG, TILE, EDGE, TEXT, MUTED = "#0B1020", "#151C36", "#26305A", "#F2F4FF", "#8A90B0"
BLUE, ORANGE, LILAC, GREEN = "#5B7CFF", "#F2A03D", "#B9C3F7", "#4FD1A5"


# ---------------------------------------------------------------- the tiles' animations
def core(t, x, y, w, h):
    """Drawing: a curve with its handles, edited live, and a LaTeX label."""
    a = np.array([x + 18, y + h - 16])
    b = np.array([x + w - 22, y + 18])
    c1 = a + [40 + 25 * math.cos(1.3 * t), -50 + 15 * math.sin(1.3 * t)]
    c2 = b + [-70 + 20 * math.sin(0.9 * t), 22]
    s = np.linspace(0, 1, 80)[:, None]
    P = (1 - s) ** 3 * a + 3 * (1 - s) ** 2 * s * c1 + 3 * (1 - s) * s ** 2 * c2 + s ** 3 * b
    sx.poly(P, stroke=BLUE, width=2.2)
    for p, q in ((a, c1), (b, c2)):
        sx.poly([p, q], stroke=MUTED, width=0.8)
        sx.circle(*q, 3, fill=TILE, stroke=LILAC, width=1.2)
        sx.rect(p[0] - 3.5, p[1] - 3.5, 7, 7, fill=LILAC, stroke=None)
    sx.tex(r"$\int_0^1 f(x)\,dx$", x + w - 12, y + h - 12, 12, TEXT, anchor="right")


def animation(t, x, y, w, h):
    """A morphing equation, back and forth."""
    u = 0.5 - 0.5 * math.cos(2 * math.pi * t / 4.0)
    cx, cy = x + w / 2, y + h / 2 + 6
    A = lambda: sx.tex(r"$(a+b)^2$", cx, cy, 20, TEXT, anchor="center")  # noqa: E731
    B = lambda: sx.tex(r"$a^2 + 2ab + b^2$", cx, cy, 20, TEXT, anchor="center")  # noqa: E731
    sx.morph(A, B, sx.ease("smooth")(min(1.0, max(0.0, 1.4 * u - 0.2))))


def plots(t, x, y, w, h):
    """A rose drawn on a polar grid."""
    r = min(w, h) / 2 - 6
    P = sx.Plot(x + w / 2 - r, y + h / 2 - r, 2 * r, 2 * r, (-1.1, 1.1), (-1.1, 1.1))
    P.polar(rings=3, spokes=12, col=EDGE, w=0.6)
    u = min(1.0, (t % 6.0) / 3.5)
    th = np.linspace(0, 2 * np.pi * u, max(2, int(400 * u)))
    if u > 0:
        P.line(np.cos(4 * th) * np.cos(th), np.cos(4 * th) * np.sin(th), ORANGE, 1.6, clip=False)


def geometry(t, x, y, w, h):
    """Two discs gliding over each other, their exact intersection filled."""
    d = 16 + 10 * math.sin(1.1 * t)
    cy, r = y + h / 2, h / 2 - 8
    a = lambda: sx.circle(x + w / 2 - d, cy, r)  # noqa: E731
    b = lambda: sx.circle(x + w / 2 + d, cy, r)  # noqa: E731
    sx.circle(x + w / 2 - d, cy, r, fill=None, stroke=LILAC, width=1.2)
    sx.circle(x + w / 2 + d, cy, r, fill=None, stroke=LILAC, width=1.2)
    sx.intersection(a, b, fill=GREEN, stroke=None, opacity=85)()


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
    S.surface(KX, KY, KZ, colors=None, stops=[(0, "#22306E"), (0.5, BLUE), (1, LILAC)], zlim=(-1.4, 1.4))
    S.place()


V10 = list(range(8))
E10 = [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4), (4, 5), (4, 6), (5, 7), (6, 7), (2, 5)]


def computer_science(t, x, y, w, h):
    """A graph laid out by forces, then as a circle, and back."""
    G = sx.Graph(V10, E10, x + 6, y + 4, w - 12, h - 8, layout="spring", r=5.5, fill=BLUE, edge_color=LILAC,
                 width=1.0, labels=False)
    C = G.relayout("circular")
    u = 0.5 - 0.5 * math.cos(2 * math.pi * t / 5.0)
    sx.morph(G, C, sx.ease("smooth")(min(1.0, max(0.0, 1.4 * u - 0.2))))


_FLOWS: dict = {}


def physics(t, x, y, w, h):
    """Stream lines of a pendulum's phase plane, and a flow along them."""
    key = (x, y, w, h)
    if key not in _FLOWS:
        P = sx.Plot(x + 4, y + 4, w - 8, h - 8, (-3.2, 3.2), (-2, 2))
        f = lambda X, Y: (Y, -np.sin(X) - 0.2 * Y)  # noqa: E731
        _FLOWS[key] = (P, Flow(P, f, density=1.0, color=GREEN, width=1.4, length=0.3, cycles=1.0))
    P, flow = _FLOWS[key]
    flow.prepare()
    sx.multi([L for L, _ in flow._lines], stroke=EDGE, width=0.6)
    flow.draw((t / 6.0) % 1.0)


def chemistry(x, y, w, h):
    """Benzene, greyed: a pack still to come."""
    cx, cy, r = x + w / 2, y + h / 2, h / 2 - 8
    a = np.radians(90 + 60 * np.arange(6))
    P = np.c_[cx + r * np.cos(a), cy - r * np.sin(a)]
    sx.poly(P, closed=True, stroke=MUTED, width=1.4)
    for i in (0, 2, 4):
        p, q = P[i], P[(i + 1) % 6]
        m = (p + q) / 2
        inward = (np.array([cx, cy]) - m) * 0.18
        sx.poly([p + (q - p) * 0.18 + inward, q - (q - p) * 0.18 + inward], stroke=MUTED, width=1.2)


def proteins(x, y, w, h):
    """An alpha helix as a ribbon, greyed: a pack still to come."""
    s = np.linspace(0, 1, 200)
    X = x + 14 + (w - 28) * s
    for k, op in ((0, 55), (np.pi, 100)):
        sx.poly(np.c_[X, y + h / 2 + (h / 2 - 10) * np.sin(6 * np.pi * s + k)], stroke=MUTED, width=2.2, opacity=op)


# ---------------------------------------------------------------- the grid
# (title, module, animation(t, x, y, w, h) or a still for a pack to come, still to come)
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
    x, y, w, h = box
    title, module, _, _ = TILES[i]
    sx.rect(x, y, w, h, radius=12, fill=TILE, stroke=EDGE, width=1, dash=[4, 3] if soon else None)
    sx.tex(rf"\textsf{{\textbf{{{title}}}}}", x + 14, y + h - 12, 11, MUTED if soon else TEXT)
    sx.tex(rf"\texttt{{{module}}}", x + w - 14, y + h - 12, 8, MUTED, anchor="right")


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
        if soon:
            draw(*art)
        else:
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
