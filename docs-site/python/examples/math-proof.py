# Examples for splinx.math.proof. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Proof
import os

import numpy as np
from splinx import draw as sx
from splinx.anim import persist as p
import splinx.math as sm

t = sm.math_theme()
with p.Scene("math-proof-Proof", 640, 360, fps=24) as sc:
    sx.background(t.bg)
    P = sx.Plot(330, 20, 300, 320, (-2.4, 2.4), (-2.56, 2.56))
    G = sm.Construction(P, scale=0.7)
    O = G.point(0, 0, "O", offset=(-5, 18), col=t.lilac)
    circ = G.circle(O, 2.0, col=t.violet, w=1.6)
    A, B = G.on(circ, np.pi, "A", offset=(-16, 5)), G.on(circ, 0.0, "B", offset=(7, 5))
    X = G.on(circ, 2.1, "P", offset=(-6, -9), col="#FFFFFF")
    legs = [G.segment(X, A, col=t.sky, w=1.8), G.segment(X, B, col=t.sky, w=1.8)]
    radii = [G.equal_ticks(O, 1, B=q, col=t.lilac) for q in (A, X, B)]
    right = G.angle(A, X, B, radius=0.3, col="#FFFFFF")       # a right angle: marked with a square

    pf = sm.Proof(sc, x=24, y=30, width=270, size=13)
    pf.given(r"$AB$ is a diameter, $P$ is on the circle.", show=[circ, G.segment(A, B, col=t.soft), O, A, B, X],
             say="Take a diameter A B and a point P on the circle.")
    pf.step(r"$OA = OP = OB$, all radii.", show=[G.segment(O, X, col=t.lilac, dash=[4, 3])], mark=radii,
            say="O A, O P and O B are radii.", at="radii")
    pf.claim(r"$\angle APB = 90^\circ$.", show=legs, mark=[right], say="So the angle at P is a right angle.",
             at="right")
    pf.qed()
    pf.finish(1.0)
    sc.export(os.path.abspath("math-proof-Proof.mp4"), scale=1.5)
