"""The inscribed angle theorem as a narrated proof: the angle at the centre is twice the angle at the circumference.
The diameter through P splits the figure into two isosceles triangles; the exterior angle of each at O is twice its
base angle, and adding the two gives the theorem. Each step tags its statement, the parts it uses, its marks and one
line of narration, and its beats start on a word of that line.

Run: python examples/math/inscribed_angle_proof.py (writes figs/inscribed_angle_proof.mp4 and .splinx).
"""
import os

import numpy as np
from splinx import draw as sx
from splinx.anim import persist as p
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
os.makedirs("figs", exist_ok=True)
th = 1.75                                                      # where P sits on the circle (radians)

with p.Scene("inscribed_angle_proof", W, H, fps=30) as sc:
    sx.background(t.bg)
    P = sx.Plot(440, 40, 480, 460, (-2.6, 2.6), (-2.49, 2.49))
    G = sm.Construction(P)
    O = G.point(0, 0, "O", offset=(-22, 4), col=t.lilac)
    circ = G.circle(O, 2.2, col=t.violet, w=2.0)
    A = G.on(circ, -2.45, "A", offset=(-22, 14))
    B = G.on(circ, -0.55, "B", offset=(10, 14))
    X = G.on(circ, th, "P", offset=(-6, -12), col="#FFFFFF")
    Q = G.on(circ, th - np.pi, "Q", offset=(4, 20), col=t.lilac)
    pa, pb = G.segment(X, A, col=t.sky, w=2.2), G.segment(X, B, col=t.sky, w=2.2)
    oa, ob = G.segment(O, A, col=t.soft, w=1.6), G.segment(O, B, col=t.soft, w=1.6)
    pq = G.segment(X, Q, col=t.lilac, w=1.6, dash=[5, 4])
    central = G.angle(A, O, B, radius=0.3, col="#FFFFFF", opacity=22)
    ticks_a = [G.equal_ticks(O, 1, B=A, col=t.ink), G.equal_ticks(O, 1, B=X, col=t.ink)]
    alpha = [G.angle(X, A, O, radius=0.5, col=t.sky, label=r"\alpha"),
             G.angle(O, X, A, radius=0.62, col=t.sky, label=r"\alpha")]
    two_alpha = G.angle(A, O, Q, radius=0.58, col=t.sky, label=r"2\alpha", gap=0.36)
    beta = [G.angle(O, B, X, radius=0.5, arcs=2, col=t.lilac, label=r"\beta"),
            G.angle(B, X, O, radius=0.62, arcs=2, col=t.lilac, label=r"\beta")]
    two_beta = G.angle(Q, O, B, radius=0.58, arcs=2, col=t.lilac, label=r"2\beta", gap=0.36)
    tick_b = G.equal_ticks(O, 1, B=B, col=t.ink)

    pf = sm.Proof(sc, x=48, y=46, width=360, size=17)
    pf.given(r"$A$, $B$ and $P$ lie on a circle with centre $O$.", show=[circ, O, A, B, X],
             say="Take three points A, B and P on a circle with centre O.")
    pf.claim(r"$\angle AOB = 2\,\angle APB$.", show=[pa, pb, oa, ob, central],
             say="The angle at the centre is twice the angle at the circumference.", at="centre")
    pf.construct(r"The diameter $PQ$ through $O$.", show=[pq, Q], say="Draw the diameter from P through the centre.",
                 at="diameter")
    pf.step(r"$OA = OP$: triangle $AOP$ is isosceles, with base angles $\alpha$.", mark=ticks_a + alpha,
            say="O A and O P are radii, so the triangle A O P is isosceles: both base angles are alpha.", at="radii")
    pf.step(r"Its exterior angle at $O$ is $\angle AOQ = 2\alpha$.", show=[two_alpha],
            say="Its exterior angle at O is the sum of the other two: two alpha.", at="exterior")
    pf.step(r"Likewise $OB = OP$ gives $\angle BOQ = 2\beta$.", mark=[tick_b] + beta, show=[two_beta],
            say="In the same way, the triangle B O P gives two beta.", at="same")
    pf.step(r"So $\angle AOB = 2\alpha + 2\beta = 2\,\angle APB$.", highlight=[pa, pb, oa, ob],
            say="Added up, the angle at the centre is two alpha plus two beta: twice the angle at P.", at="Added")
    pf.qed()
    pf.finish(1.5)
    sc.save(os.path.abspath("figs/inscribed_angle_proof.splinx"))
    sc.export(os.path.abspath("figs/inscribed_angle_proof.mp4"), scale=1)
