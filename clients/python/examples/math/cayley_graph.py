"""The Cayley graph of D₆ (the symmetries of a hexagon): a node per element, an arrow g → r g for the rotation r
(sky) and a line g — s g for the reflection s (lilac). The rotations form the outer ring, the reflections the inner
one; a token walks the word s r r s r r r, landing where the product says.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/cayley_graph.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
D = sm.Dihedral(6)
nodes, edges = sm.cayley_graph(D, ["r", "s"], radius=1.0)
C, R = np.array([600.0, 275.0]), 205.0
pos = np.c_[C[0] + R * nodes[:, 0], C[1] - R * nodes[:, 1]]
word = ["s", "r", "r", "s", "r", "r", "r"]
path = [0]
for w in word:
    path.append(D.mul(D.index(w), path[-1]))
walk = sx.Value(0.0)
show = sx.Value(0.0)


def graph():
    a = show()
    for g, h, name in edges:
        p, q = pos[g], pos[h]
        if name == "r":
            sx.arrow(p + (q - p) * 0.14, p + (q - p) * 0.86, t.sky, 1.6, head=8, glow=True)
        elif g < h:
            sx.line(*p, *q, stroke=t.lilac, width=1.4, opacity=round(100 * a))
    for g, p in enumerate(pos):
        sx.circle(*p, 17, fill=t.panel, stroke=t.sky if g < D.n else t.violet, width=1.6)
        sx.tex(f"${D.tex_names[g]}$", p[0], p[1] + 6, 14, t.ink, "center")


def token():
    k = min(int(walk()), len(word))
    u = walk() - k
    a = pos[path[k]]
    b = pos[path[min(k + 1, len(word))]]
    p = a + (b - a) * sx.ease("smooth")(u if k < len(word) else 0.0)
    sx.circle(*p, 8, fill="#FFFFFF", stroke=None, glow={"color": t.sky, "size": 14})
    done = " ".join(word[:k])
    sx.text("word: " + (done or "—"), 40, 140, 18, t.lilac)
    sx.text(f"at: {D.names[path[k]]}", 40, 172, 18, t.ink)


def caption():
    sx.tex(r"Cayley graph of $D_6$", 40, 90, 26, t.ink)
    sx.text("→ r (rotate)", 40, 220, 15, t.sky)
    sx.text("— s (reflect)", 40, 246, 15, t.lilac)


sx.background(t.bg)
sx.add(graph, caption)
sx.play(show.to(1.0), duration=1.5, label="the graph")
sx.add(token)
for k in range(1, len(word) + 1):
    sx.play(walk.to(float(k)), duration=1.1, ease="linear", label=word[k - 1])
sx.wait(1.5)
sx.Anim("cayley_graph", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
