"""The README's hero figure: four panels on one artboard (two plots, two 3D figures), drawn with Jonziér.

Run:  python readme_hero.py [out_dir]   writes out_dir/hero.pdf (default: the current folder)
"""
import numpy as np

from jonzier import draw as jz

DEEP, BLUE, LAV, MINT, GREY, HAIRC = "#1B2A4A", "#3B5BDB", "#B9C3F7", "#2FBF8F", "#9AA3B2", "#E6E8EF"
VIOLET = "#7048E8"
SURF = [(0, "#1B2A4A"), (0.35, "#3B5BDB"), (0.7, "#B9C3F7"), (1, "#F7F8FC")]
CYC = [(0, "#3B5BDB"), (0.5, "#F7F8FC"), (1, "#2FBF8F")]
W, H = 960, 560


def title(letter, text, x, y):
    jz.tex(rf"\textbf{{{letter}}}", x, y, 9, jz.INK)
    jz.tex(text, x + 12, y, 8.5, jz.INK)


def logaxes(P, xs, ys, xl, yl):
    jz.multi([[[P.x0, P.Y(v)], [P.x0 + P.w, P.Y(v)]] for v in ys], stroke=HAIRC, width=0.45, fill=None)
    jz.multi([[[P.X(v), P.y0], [P.X(v), P.y0 + P.h]] for v in xs], stroke=HAIRC, width=0.45, fill=None)
    jz.poly([[P.x0, P.y0 + P.h], [P.x0 + P.w, P.y0 + P.h]], stroke=DEEP, width=0.6, fill=None)
    jz.poly([[P.x0, P.y0], [P.x0, P.y0 + P.h]], stroke=DEEP, width=0.6, fill=None)
    for v in ys:
        jz.tex(rf"$10^{{{v}}}$", P.x0 - 4, float(P.Y(v)), 6.4, GREY, "right", valign="middle")
    for v in xs:
        jz.tex(rf"$10^{{{v}}}$", float(P.X(v)), P.y0 + P.h + 4, 6.4, GREY, "center", valign="top")
    jz.tex(xl, P.x0 + P.w, P.y0 + P.h + 17, 6.8, GREY, "right", valign="top")
    jz.tex(yl, P.x0 - 4, P.y0 - 9, 6.8, GREY, "right")


def convergence(ox, oy):
    title("a", "Convergence of one-step methods", ox, oy)
    P = jz.Plot(ox + 44, oy + 26, 300, 180, (-3.2, -0.3), (-17.5, 0.5))
    logaxes(P, [-3, -2, -1], [-16, -12, -8, -4, 0], r"step size $h$", r"error $\|u_h - u\|_\infty$")
    lh = np.linspace(-3, -0.5, 6)
    for (name, p, c0, col) in [("Euler", 1, 0.2, GREY), ("Heun", 2, -0.3, LAV), ("RK4", 4, -0.9, BLUE),
                               ("Gauss--Legendre 3", 6, -1.6, VIOLET)]:
        le = np.maximum(c0 + p * lh + 0.06 * np.sin(5 * lh), -15.6 + 0.25 * np.sin(9 * lh))  # round-off floor
        P.line(lh, le, col, 1.3)
        P.dots(lh, le, 1.9, col)
        P.text(name, lh[-1], le[-1], 6.4, col, "left", dx=6, dy=2)
    # slope triangles under RK4 and Euler
    for (x0, y0, p) in [(-2.4, -0.9 + 4 * -2.4 - 1.0, 4), (-2.4, 0.2 - 2.4 - 1.0, 1)]:
        a, b, c = P.P([x0, x0 + 0.5, x0 + 0.5], [y0, y0, y0 + 0.5 * p])
        jz.poly([a, b, c], True, fill="#F3F5FB", stroke=DEEP, width=0.5)
        jz.tex(f"${p}$", float(b[0]) + 3, float((b[1] + c[1]) / 2), 6.2, DEEP, "left", valign="middle")


def density(ox, oy):
    title("b", "Posterior of the diffusion coefficient", ox, oy)
    rng = np.random.default_rng(7)
    s = np.r_[rng.gamma(9, 0.11, 6000)]
    P = jz.Plot(ox + 44, oy + 26, 330, 180, (0, 2.2), (0, 1.75))
    jz.multi([[[P.x0, P.Y(v)], [P.x0 + P.w, P.Y(v)]] for v in (0.5, 1.0, 1.5)], stroke=HAIRC, width=0.45, fill=None)
    edges = np.linspace(0, 2.2, 45)
    hist, _ = np.histogram(s, edges, density=True)
    lo, hi = np.quantile(s, [0.025, 0.975])
    for a, b, v in zip(edges[:-1], edges[1:], hist):
        inside = lo <= (a + b) / 2 <= hi
        x0, x1 = float(P.X(a)) + 0.4, float(P.X(b)) - 0.4
        jz.rect(x0, float(P.Y(v)), x1 - x0, float(P.Y(0) - P.Y(v)), fill=LAV if inside else "#E3E7FA", stroke=None)
    x = np.linspace(0.01, 2.2, 300)
    from math import gamma
    k, th = 9, 0.11
    f = x ** (k - 1) * np.exp(-x / th) / (gamma(k) * th ** k)
    P.line(x, f, BLUE, 1.5)
    mu = s.mean()
    P.lines([([mu, mu], [0, 1.6])], DEEP, 0.7, dash=[2.5, 2])
    P.text(rf"$\hat\mu = {mu:.2f}$", mu, 1.62, 6.6, DEEP, "left", dx=3)
    jz.poly([[float(P.X(lo)), float(P.Y(0)) + 8], [float(P.X(hi)), float(P.Y(0)) + 8]], stroke=BLUE, width=0.8, fill=None)
    for v in (lo, hi):
        jz.poly([[float(P.X(v)), float(P.Y(0)) + 5.5], [float(P.X(v)), float(P.Y(0)) + 10.5]], stroke=BLUE, width=0.8, fill=None)
    jz.tex(r"$95\%$ credible interval", float(P.X((lo + hi) / 2)), float(P.Y(0)) + 13, 6.2, BLUE, "center", valign="top")
    jz.poly([[P.x0, P.y0 + P.h], [P.x0 + P.w, P.y0 + P.h]], stroke=DEEP, width=0.6, fill=None)
    for v in (0, 0.5, 1.0, 1.5, 2.0):
        jz.tex(f"${v:g}$", float(P.X(v)), P.y0 + P.h + 26, 6.4, GREY, "center", valign="top")
    jz.tex(r"$D$", P.x0 + P.w, P.y0 + P.h + 26, 6.8, GREY, "left", valign="top")
    jz.tex(r"$p(D \mid \mathrm{data})$", P.x0, P.y0 - 9, 6.8, GREY, "left")


def riemann(ox, oy):
    title("c", r"Riemann surface of $w = \sqrt{z}$", ox, oy)
    r, t = np.meshgrid(np.linspace(0.02, 1, 26), np.linspace(0, 4 * np.pi, 140))
    X, Y = r * np.cos(t), r * np.sin(t)
    Z = np.sqrt(r) * np.cos(t / 2)
    S = jz.Scene3D(420, 230, -58, 24, ((-1, 1), (-1, 1), (-1, 1)), aspect=(1, 1, 0.75), ox=ox, oy=oy + 14,
                   res=2.6)
    S.floor(grid=3)
    S.surface(X, Y, Z, colors=jz.cmap(np.sqrt(r) * np.sin(t / 2), -1, 1, CYC), shade=0.5)
    S.place("riemann")
    S.mesh(X, Y, Z, every=(10, 5), col="#FFFFFF", w=0.3)
    S.axes_labels(r"$\mathrm{Re}\,z$", r"$\mathrm{Im}\,z$", r"$\mathrm{Re}\,w$", size=6.8)
    jz.tex(r"colour: $\mathrm{Im}\,w$", ox + 420, oy + 228, 6.2, GREY, "right")


def tube(c, r, n=16):
    """Grid of a tube of radius r around the closed curve c (m×3), with parallel-transport frames."""
    T = np.gradient(c, axis=0)
    T /= np.linalg.norm(T, axis=1, keepdims=True)
    N = np.cross(T[0], [0.0, 0.0, 1.0])
    N /= np.linalg.norm(N)
    frames = []
    for k in range(len(c)):
        N = N - np.dot(N, T[k]) * T[k]
        N /= np.linalg.norm(N)
        frames.append((N, np.cross(T[k], N)))
    a = np.linspace(0, 2 * np.pi, n)
    P = np.array([[c[k] + r * (np.cos(s) * frames[k][0] + np.sin(s) * frames[k][1]) for s in a] for k in range(len(c))])
    return P[..., 0], P[..., 1], P[..., 2]


def knot(ox, oy):
    title("d", r"The trefoil $T_{2,3}$ on a torus", ox, oy)
    R, rr = 1.0, 0.42
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 90), np.linspace(0, 2 * np.pi, 36))
    TX, TY, TZ = (R + rr * np.cos(v)) * np.cos(u), (R + rr * np.cos(v)) * np.sin(u), rr * np.sin(v)
    s = np.linspace(0, 2 * np.pi, 420)
    c = np.c_[(R + rr * np.cos(3 * s)) * np.cos(2 * s), (R + rr * np.cos(3 * s)) * np.sin(2 * s), rr * np.sin(3 * s)]
    KX, KY, KZ = tube(c, 0.085, 14)
    S = jz.Scene3D(420, 230, -40, 38, ((-1.5, 1.5), (-1.5, 1.5), (-0.6, 0.6)), aspect=(1, 1, 0.4), ox=ox, oy=oy + 14,
                   res=2.6, zoom=1.45)
    S.surface(KX, KY, KZ, colors=jz.cmap(np.repeat(np.cos(s)[:, None], KX.shape[1], 1), -1, 1, CYC), shade=0.55)
    S.surface(TX, TY, TZ, colors=np.full(TX.shape + (3,), [185, 195, 247], float), alpha=70, shade=0.4)
    S.place("knot")
    S.mesh(TX, TY, TZ, every=(6, 6), col="#8C9BEA", w=0.25)
    jz.tex(r"$\gamma(s) = \big((1 + \tfrac{2}{5}\cos 3s)\,e^{2is},\ \tfrac{2}{5}\sin 3s\big)$", ox + 420, oy + 228, 6.6,
           DEEP, "right")


def hero():
    convergence(30, 34)
    density(510, 34)
    riemann(30, 306)
    knot(510, 306)


if __name__ == "__main__":
    import sys

    jz.OUT = sys.argv[1] if len(sys.argv) > 1 else "."
    jz.single("hero", W, H, hero, check=True)
