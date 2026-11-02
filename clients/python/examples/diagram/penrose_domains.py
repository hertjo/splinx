"""Venn diagrams, graphs, vectors and geometry figures laid out automatically: Penrose's bundled domains in Splinx: for each, only a Substance is written (the Domain and Style come with Splinx)
and the optimiser draws it. Graphs lay themselves out, vectors keep their sum and right angle, a construction keeps its
midpoint and right angle, sets keep who contains whom. All four settle at once from random starts.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_domains.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 1740, 900
th = sm.math_theme()
SUBSTANCES = {
    "graphs": "Node a, b, c, d, e, f\nEdge(a, b)\nEdge(a, c)\nEdge(b, d)\nEdge(c, d)\nEdge(d, e)\nEdge(e, f)\nEdge(c, f)\n"
              "Root(a)\nAutoLabel All",
    "linear": "VectorSpace X\nVector u, v\nw := Add(u, v)\nIn(u, X)\nIn(v, X)\nIn(w, X)\nOrthogonal(u, v)\n"
              "Label u $\\vec u$\nLabel v $\\vec v$\nLabel w $\\vec u + \\vec v$",
    "geometry": "Point A, B, C, M\nSegment(A, B)\nSegment(B, C)\nSegment(C, A)\nSegment(C, M)\nMidpoint(M, A, B)\n"
                "RightAngle(A, C, B)\nAutoLabel All",
    "sets": "Set A, B, C, D, E\nSubset(B, A)\nSubset(D, B)\nDisjoint(C, A)\nIntersecting(E, C)\nAutoLabel All",
}
DIAGRAMS = {}
for i, (name, sub) in enumerate(SUBSTANCES.items()):
    ox, oy = 10 + (i % 2) * 865, 10 + (i // 2) * 450     # a text column, then the diagram's 640 × 440 canvas
    DIAGRAMS[name] = (sx.penrose(name, sub + "\n", x=ox + 215, y=oy, seed=3), ox, oy)
settle = sx.Value(0.0)


def panels():
    for name, (D, ox, oy) in DIAGRAMS.items():
        sx.rect(ox, oy, 855, 440, radius=12, fill=th.panel, stroke=th.grid, opacity=80)
        sx.text(f'sx.penrose("{name}", substance)', ox + 16, oy + 26, 13, th.sky)
        for k, line in enumerate(SUBSTANCES[name].splitlines()):
            sx.text(line, ox + 16, oy + 52 + 17 * k, 11.5, th.soft, font="Menlo")


def diagrams():
    for D, _, _ in DIAGRAMS.values():
        D.settle(settle())


sx.background(th.bg)
sx.add(panels, diagrams)
sx.play(settle.to(1.0), duration=3.5, ease="out_cubic", label="settle")
sx.wait(2)
sx.Anim("penrose_domains", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
