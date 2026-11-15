from splinx import draw as sx

# commutative diagrams: objects as LaTeX at grid points, morphisms as arrows that stop short of the labels
INK, ACCENT = "#212529", "#3B5BDB"

def node(name, x, y, size=10):
    sx.tex(name, x, y, size, anchor="center", valign="middle")
    b = sx.texbox(name, size)
    return {"x": x, "y": y, "w": b["w"] / 2 + 4, "h": (b["ascent"] + b["descent"]) / 2 + 3}

def mor(a, b, label=None, side=1, col=INK, dash=None, tip="stealth", size=8):
    """An arrow from a to b, clipped to the boxes round both labels, with its label on one side."""
    import numpy as np
    p, q = np.array([a["x"], a["y"]]), np.array([b["x"], b["y"]])
    d = (q - p) / np.linalg.norm(q - p)
    cut = lambda n, s: min(n["w"] / max(abs(d[0]), 1e-9), n["h"] / max(abs(d[1]), 1e-9))
    p, q = p + d * cut(a, 1), q - d * cut(b, -1)
    sx.arrow(p, q, col, w=0.7, head=5, tip=tip, dash=dash)
    if label:
        m, n = (p + q) / 2, np.array([d[1], -d[0]]) * side
        sx.tex(label, m[0] + n[0] * 8, m[1] + n[1] * 8, size, col, anchor="center", valign="middle")

with sx.doc("science-figures-maths-commutative", 520, 190):
    # (a) a pullback, with the unique map from a cone over it
    Q = node("$Q$", 30, 30)
    P = node(r"$X \times_Z Y$", 110, 80)
    X = node("$X$", 220, 80)
    Y = node("$Y$", 110, 160)
    Z = node("$Z$", 220, 160)
    mor(P, X, r"$\pi_1$"); mor(P, Y, r"$\pi_2$", side=-1); mor(X, Z, "$f$", side=-1); mor(Y, Z, "$g$", side=1)
    mor(Q, X, "$a$", col=ACCENT); mor(Q, Y, "$b$", side=-1, col=ACCENT)
    mor(Q, P, r"$\exists!$", col=ACCENT, dash=[2.5, 1.5], side=-1)
    sx.poly([[118, 101], [126, 101], [126, 93]], stroke=INK, width=0.6, fill=None)        # the pullback corner

    # (b) a morphism of short exact sequences and the connecting map of the snake lemma
    xs, top, mid = [280, 335, 390, 445], 50, 120
    A = [node(s, x, top) for s, x in zip(["$0$", "$A$", "$B$", "$C$"], xs)]
    B = [node(s, x, mid) for s, x in zip(["$A'$", "$B'$", "$C'$", "$0$"], xs[1:] + [500])]
    for u, v, lab in [(A[0], A[1], None), (A[1], A[2], "$i$"), (A[2], A[3], "$p$")]:
        mor(u, v, lab, side=1)
    for u, v, lab in [(B[0], B[1], "$i'$"), (B[1], B[2], "$p'$"), (B[2], B[3], None)]:
        mor(u, v, lab, side=-1)
    for u, v, lab in zip(A[1:], B[:3], [r"$\alpha$", r"$\beta$", r"$\gamma$"]):
        mor(u, v, lab, side=-1)
    sx.tex(r"$\ker\gamma \xrightarrow{\ \delta\ } \operatorname{coker}\alpha$", 390, 170, 9, ACCENT, anchor="center")

    sx.tex(r"\textbf{a}", 8, 12, 9); sx.tex(r"\textbf{b}", 270, 12, 9)
