"""Manifold harmonics on the Stanford bunny: the eigenfunctions of its Laplace–Beltrami operator, L φ = λ M φ, the
surface's own Fourier basis. The first few are slow waves over the whole body (painted on the small bunnies);
projecting the bunny's coordinates onto the first K of them rebuilds it from low frequencies up: a blob, a potato,
ears, then fur.

400 eigenmodes of a 35,000-vertex mesh: native shift-invert Lanczos, about 20 s once (kept between runs).
Run from the app's Script panel to watch it on the timeline, or: python examples/gp/manifold_harmonics.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
W, H = 1200, 680
th = sm.math_theme()
V0, F0 = sm.stanford_bunny()
V0 = V0 @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T   # the scan is y-up; the scene is z-up
V, F, _ = gp.fill_holes(V0, F0)
KMAX = 400


@sx.cached
def harmonics(V, F, k):
    lam, phi = gp.eigenmodes(V, F, k)
    M = gp.mass(V, F)
    return lam, phi, phi.T @ (M[:, None] * V)          # the coordinates' coefficients


LAM, PHI, COEF = harmonics(V, F, KMAX)
def diverging(v):
    """Signed values as colours: deep violet (−), lilac (0), sky (+), saturating at the bulk of the values."""
    t = np.clip(v / float(np.percentile(np.abs(v), 85)), -1, 1)[:, None]
    mid, pos, neg = np.array([150, 145, 220.0]), np.array([30, 175, 245.0]), np.array([70, 40, 190.0])
    return np.where(t > 0, mid + (pos - mid) * t, mid + (neg - mid) * -t)


MODE_COLORS = [diverging(PHI[:, k]) for k in range(1, 7)]
show, modes, build, spin = (sx.Value(0.0) for _ in range(4))


def rebuilt(K):
    """The bunny from its first K harmonics (K fractional: blended between whole numbers)."""
    lo = max(1, int(K))
    f = K - lo
    A = PHI[:, :lo] @ COEF[:lo]
    if f > 0 and lo < KMAX:
        A = A + f * np.outer(PHI[:, lo], COEF[lo])
    return A


def big():
    b = build()
    K = 1 + (KMAX - 1) * b ** 2.2 if b > 0 else KMAX
    X = rebuilt(K) if b > 0 else V
    S = sx.Scene3D(560, 560, ox=630, oy=20, camera=sx.orbit(spin(), az0=-70, el=14, zoom=1.3), box=((-1, 1),) * 3,
                   aspect=(1, 1, 1), fit="sphere")
    sm.draw_mesh(S, X - V.mean(0), F, material="ceramic", name="bunny", place=False)
    S.place("bunny")
    if b > 0:
        sx.text(f"K = {int(round(K))}", 905, 610, 22, th.sky, anchor="center", font="Menlo")


def small():
    m = modes()
    for i in range(6):
        if m <= i / 6:
            continue
        ox, oy = 30 + 165 * (i % 3), 360 + 140 * (i // 3)
        S = sx.Scene3D(165, 140, ox=ox, oy=oy, camera=sx.orbit(0.05, az0=-70, el=14, zoom=1.15),
                       box=((-1, 1),) * 3, aspect=(1, 1, 1), fit="sphere")
        sm.draw_mesh(S, V - V.mean(0), F, colors=MODE_COLORS[i], material="matte", name=f"mode{i}", place=False)
        S.place(f"mode{i}")
        sx.tex(rf"$\varphi_{i + 1}$", ox + 22, oy + 26, 16, th.soft, anchor="center")


def text():
    sx.text("manifold harmonics", 40, 70, 24, th.ink)
    sx.tex(r"$L\,\varphi_k = \lambda_k\,M\,\varphi_k$", 40, 140, 24, th.sky)
    sx.text("the surface's own Fourier basis", 40, 172, 14, th.soft)
    if build() > 0:
        sx.tex(r"$x \approx \sum_{k<K} \langle x, \varphi_k\rangle_M\, \varphi_k$", 40, 240, 22, th.sky)
        sx.text("the bunny from its first K harmonics:", 40, 274, 14, th.soft)
        sx.text("low frequencies first, then the detail", 40, 296, 14, th.soft)
    if modes() > 0:
        sx.text("the first harmonics: slow waves over the body", 40, 345, 13, th.soft)
    sx.text("35,000 vertices · 400 eigenmodes (shift-invert Lanczos)", 40, 668, 12, th.soft)


sx.background(th.bg)
sx.add(text, small, big)
sx.play(spin.to(0.1), duration=1.0, label="the bunny")
sx.play(modes.to(1.0), spin.to(0.3), duration=3.0, ease="linear", label="its first harmonics")
sx.play(build.to(1.0), spin.to(1.2), duration=12.0, ease="linear", label="rebuilt from K harmonics")
sx.play(spin.to(1.5), duration=2.0, label="400 harmonics")
sx.Anim("gp_manifold_harmonics", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
