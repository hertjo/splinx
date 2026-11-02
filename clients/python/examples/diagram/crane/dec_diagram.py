"""Discrete exterior calculus in two diagrams (the DEC lecture slides: "Exterior Derivative Commutes w/
Discretization" and "Discrete Exterior Calculus — Basic Operators"), redrawn and animated. First the square: take the
smooth d then discretize (∫, the de Rham map), or discretize then take the discrete d̂: the same. Then the operators
in 2D, primal forms on top and dual forms below, and the Laplacian traced round them,
Δ = ⋆₀⁻¹ d₀ᵀ ⋆₁ d₀ (a 0-form: d₀, ⋆₁, d₀ᵀ, and back up by ⋆₀⁻¹).

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/dec_diagram.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 680
INK, BAR, LIT = "#151515", "#C3C4E3", "#3B3FA8"
square, route1, route2, ops, lap = (sx.Value(0.0) for _ in range(5))


def title(s):
    sx.rect(0, 0, W, 86, fill=BAR, stroke=None)
    sx.tex(rf"\textit{{{s}}}", 40, 58, 40, INK)


def node(s, p, lit=0.0, size=34):
    if lit > 0:
        sx.circle(p[0], p[1] - 4, 34, fill=LIT, stroke=None, opacity=18 * lit)
    sx.tex(s, p[0], p[1], size, LIT if lit > 0.5 else INK, anchor="center", valign="middle")


def edge(a, b, label, side, k=1.0, lit=0.0, size=28):
    """An arrow a → b (trimmed off the nodes), its label to one side."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    u = (b - a) / np.linalg.norm(b - a)
    p, q = a + u * 52, b - u * 52
    if k <= 0:
        return
    q = p + (q - p) * min(1, k)
    col = LIT if lit > 0 else INK
    sx.arrow(p, q, col, 3.0 if lit > 0 else 1.6, head=11)
    m = (p + q) / 2 + np.asarray(side, float)
    sx.tex(label, m[0], m[1], size, col, anchor="center", valign="middle")


def commuting():
    s = square()
    if s <= 0 or ops() > 0.5:
        return
    title("Exterior Derivative Commutes w/ Discretization")
    A, B, C, D = (np.array(p, float) for p in ((420, 260), (780, 260), (420, 560), (780, 560)))
    r1, r2 = route1(), route2()
    node(r"$\alpha$", A, lit=max(r1 > 0, r2 > 0) * 1.0)
    node(r"$d\alpha$", B, lit=float(r1 > 0.45))
    node(r"$\hat\alpha$", C, lit=float(r2 > 0.45))
    node(r"$\widehat{d\alpha}$", D, lit=float(r1 > 0.95 or r2 > 0.95))
    edge(A, B, "$d$", (0, -30), k=s * 2, lit=float(r1 > 0) * (r2 <= 0))
    edge(B, D, r"$\int$", (32, 0), k=s * 2 - 0.5, lit=float(r1 > 0.45) * (r2 <= 0))
    edge(A, C, r"$\int$", (-32, 0), k=s * 2 - 0.5, lit=float(r2 > 0))
    edge(C, D, r"$\hat d$", (0, -30), k=s * 2 - 1, lit=float(r2 > 0.45))
    if r2 > 0.95:
        sx.tex(r"$\int d\alpha = \hat d \int \alpha$ \quad (Stokes)", 600, 640, 28, LIT, anchor="center")


def operators():
    o = ops()
    if o <= 0:
        return
    title(r"Discrete Exterior Calculus---Basic Operators")
    xs, top, bot = (300, 560, 820), 230, 520
    T = [np.array([x, top], float) for x in xs]
    B = [np.array([x, bot], float) for x in xs]
    t = lap()
    path = [(0, None), (1, "d0"), (2, "s1"), (3, "dT0"), (4, "s0inv")]
    k = int(t * 4.0 + 1e-9) if t > 0 else -1           # how many of the four steps are done
    lit = {name for n, name in path[1:k + 1]}
    node(r"$\Omega_0$", T[0], lit=float(t > 0))
    node(r"$\Omega_1$", T[1], lit=float(k >= 1))
    node(r"$\Omega_2$", T[2])
    node(r"$\Omega_2^\star$", B[0], lit=float(k >= 3))
    node(r"$\Omega_1^\star$", B[1], lit=float(k >= 2))
    node(r"$\Omega_0^\star$", B[2])
    edge(T[0], T[1], r"$d_0$", (0, -32), k=o * 3, lit=float("d0" in lit))
    edge(T[1], T[2], r"$d_1$", (0, -32), k=o * 3 - 0.3)
    edge(T[0], B[0], r"$\star_0$", (-34, 0), k=o * 3 - 0.6)
    edge(T[1], B[1], r"$\star_1$", (-34, 0), k=o * 3 - 0.6, lit=float("s1" in lit))
    edge(T[2], B[2], r"$\star_2$", (-34, 0), k=o * 3 - 0.6)
    edge(B[1], B[0], r"$d_0^{\mathsf T}$", (0, 36), k=o * 3 - 1.2, lit=float("dT0" in lit))
    edge(B[2], B[1], r"$d_1^{\mathsf T}$", (0, 36), k=o * 3 - 1.2)
    if "s0inv" in lit:   # back up: ⋆₀ inverted
        a, b = B[0] + [-52, 0], T[0] + [-52, 0]
        edge(a, b, r"$\star_0^{-1}$", (-46, 0), lit=1.0)
    if o > 0.8:
        sx.tex(r"$\Omega_k$ --- primal $k$-forms", 40, 620, 24, INK)
        sx.tex(r"$\Omega_k^\star$ --- dual $k$-forms", 40, 658, 24, INK)
    if t > 0:   # the formula, built from the right as the path goes round
        terms = [r"d_0", r"\star_1", r"d_0^{\mathsf T}", r"\star_0^{-1}"]
        shown = terms[:max(0, k)]
        s = " ".join(reversed(shown))
        sx.tex(rf"$\Delta = {s}$" if shown else r"$\Delta = \;?$", 1075, 380, 30, LIT, anchor="center")
        moving = path[min(k + 1, 4)] if k < 4 else None
        if moving is not None and k >= 0:   # a dot running along the current step
            f = t * 4.0 - k
            seq = [T[0], T[1], B[1], B[0], T[0]]
            p = seq[k] + (seq[k + 1] - seq[k]) * f
            sx.circle(p[0], p[1], 8, fill=LIT, stroke=None)


sx.background("#FFFFFF")
sx.add(commuting, operators)
sx.play(square.to(1.0), duration=1.6, ease="in_out_sine", label="the square")
sx.play(route1.to(1.0), duration=1.6, ease="linear", label="smooth d, then ∫")
sx.play(route2.to(1.0), duration=1.6, ease="linear", label="∫, then discrete d̂: the same")
sx.wait(1.5)
sx.play(ops.to(1.0), duration=2.0, ease="in_out_sine", label="the basic operators in 2D")
sx.wait(0.6)
sx.play(lap.to(1.0), duration=5.0, ease="linear", label="the Laplacian round the diagram")
sx.wait(2.0)
sx.Anim("crane_dec_diagram", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
