"""A native construction and a proof played on it: Thales' theorem as the app's own Construction effect. Its free
points drag in the app (the right angle stays), and each step is a key on the Timeline.

Run: python examples/math/proof_live.py (writes figs/proof_live.splinx).
"""
import os

from splinx import draw as sx
import splinx.math as sm

os.makedirs("figs", exist_ok=True)
with sx.doc("proof_live", 960, 540):
    sx.background("#08072A")
    P = sx.Plot(440, 40, 480, 460, (-2.6, 2.6), (-2.49, 2.49))
    G = sm.Construction(P, live=True)
    O, B = G.point(0, 0, "O"), G.point(2.2, 0, "B")
    c = G.circle(O, B, "c")
    A = G.reflect(B, O, "A")
    X = G.on(c, 2.05, "P")
    ab, pa, pb = G.segment(A, B, "ab"), G.segment(X, A, "pa", w=2.2), G.segment(X, B, "pb", w=2.2)
    ticks = [G.equal_ticks(O, 1, B=p, label=f"t{p}") for p in (A, X, B)]
    right = G.angle(A, X, B, "right", readout=True, col="#FFFFFF")
    G.proof([
        {"kind": "given", "statement": "$AB$ is a diameter, $P$ is on the circle.", "show": [c, ab, O, A, B, X]},
        {"kind": "claim", "statement": "$\\angle APB = 90^\\circ$", "show": [pa, pb]},
        {"statement": "$OA = OP = OB$", "mark": ticks},
        {"kind": "qed", "statement": "$\\angle APB = 90^\\circ$ wherever $P$ is.", "mark": [right], "move": {X: {"t": 2.9}}},
    ])
    sx.session().ex("file.save", path=os.path.abspath("figs/proof_live.splinx"))
