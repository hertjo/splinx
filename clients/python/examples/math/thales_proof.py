"""Thales' theorem as a narrated proof: the angle in a semicircle is a right angle. Each step is a statement in the
column on the left, the parts of the figure it uses, its marks and one line of narration; the beats of a step start
on a word of its line, so voicing the narration in the app retimes the proof.

Run: python examples/math/thales_proof.py (writes figs/thales_proof.mp4 and figs/thales_proof.splinx).
"""
import os

import numpy as np
from splinx import draw as sx
from splinx.anim import persist as p
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
os.makedirs("figs", exist_ok=True)

with p.Scene("thales_proof", W, H, fps=30) as sc:
    sx.background(t.bg)
    P = sx.Plot(440, 40, 480, 460, (-2.6, 2.6), (-2.49, 2.49))
    G = sm.Construction(P)
    O = G.point(0, 0, "O", offset=(-6, 22), col=t.lilac)
    circ = G.circle(O, 2.2, col=t.violet, w=2.0)
    A = G.on(circ, np.pi, "A", offset=(-24, 6))
    B = G.on(circ, 0.0, "B", offset=(10, 6))
    X = G.on(circ, 2.05, "P", offset=(-8, -12), col="#FFFFFF")
    ab = G.segment(A, B, col=t.soft, w=1.6)
    pa, pb = G.segment(X, A, col=t.sky, w=2.2), G.segment(X, B, col=t.sky, w=2.2)
    op = G.segment(O, X, col=t.lilac, w=1.6, dash=[5, 4])
    radii = [G.equal_ticks(O, 1, B=A, col=t.lilac), G.equal_ticks(O, 1, B=X, col=t.lilac),
             G.equal_ticks(O, 1, B=B, col=t.lilac)]
    alpha = [G.angle(X, A, O, radius=0.42, col=t.sky, label=r"\alpha"),
             G.angle(O, X, A, radius=0.42, col=t.sky, label=r"\alpha")]
    beta = [G.angle(O, B, X, radius=0.42, arcs=2, col=t.lilac, label=r"\beta"),
            G.angle(B, X, O, radius=0.55, arcs=2, col=t.lilac, label=r"\beta")]
    right = G.angle(A, X, B, radius=0.3, col="#FFFFFF", right=True)

    pf = sm.Proof(sc, x=48, y=46, width=340, size=17)
    pf.given(r"$AB$ is a diameter of a circle with centre $O$, and $P$ is on the circle.",
             show=[circ, ab, O, A, B, X], say="Take a circle with centre O, a diameter A B, and any point P on it.")
    pf.claim(r"$\angle APB = 90^\circ$.", show=[pa, pb],
             say="We claim that the angle A P B is always a right angle.", at="claim")
    pf.construct(r"Join $O$ to $P$.", show=[op], say="Join the centre to P.", at="Join")
    pf.step(r"$OA = OP = OB$: all three are radii.", mark=radii,
            say="O A, O P and O B are all radii, so they are equal.", at="radii")
    pf.step(r"Triangles $AOP$ and $BOP$ are isosceles, so their base angles are equal.", mark=alpha + beta,
            say="So both triangles are isosceles, and their base angles are equal: alpha and beta.", at="isosceles")
    pf.step(r"In triangle $APB$: $2\alpha + 2\beta = 180^\circ$.", highlight=[pa, pb, ab],
            say="The angles of triangle A P B add up to two alphas and two betas, a straight angle.", at="angles")
    pf.step(r"So $\angle APB = \alpha + \beta = 90^\circ$.", mark=[right],
            say="So the angle at P, alpha plus beta, is ninety degrees.", at="ninety")
    pf.qed()
    pf.finish(1.5)
    sc.save(os.path.abspath("figs/thales_proof.splinx"))
    sc.export(os.path.abspath("figs/thales_proof.mp4"), scale=1)
