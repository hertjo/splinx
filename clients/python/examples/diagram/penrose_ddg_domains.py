"""Penrose's bundled domains for discrete differential geometry, each from nothing but a Substance:
``sx.penrose("simplicial", …)`` (a simplicial complex, one face picked), ``sx.penrose("trianglemesh", …)`` (corners,
circumcentres and the dual edge) and ``sx.penrose("exterior", …)`` (two vectors and the 2-vector they span). They
settle together.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_ddg_domains.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 1980, 620
th = sm.math_theme()
SUBSTANCES = {
    "simplicial": "Vertex a, b, c, d, e\nab := MkEdge(a, b)\nbc := MkEdge(b, c)\nca := MkEdge(c, a)\n"
                  "bd := MkEdge(b, d)\ncd := MkEdge(c, d)\nde := MkEdge(d, e)\nce := MkEdge(c, e)\n"
                  "f := MkFace(a, b, c)\ng := MkFace(b, d, c)\nh := MkFace(c, d, e)\nPicked(g)\nPicked(bd)\nAutoLabel All",
    "trianglemesh": "Vertex i, j, k, l\ns := MakeTriangle(i, j, k)\nt := MakeTriangle(j, i, l)\ne := MakeEdge(i, j)\n"
                    "alpha := MakeCorner(k, i, j)\nbeta := MakeCorner(l, j, i)\nd := MakeDualEdge(s, t)\n"
                    "Label i $i$\nLabel j $j$\nLabel k $k$\nLabel l $l$\nLabel alpha $\\alpha$\nLabel beta $\\beta$",
    "exterior": "Vector u, v\nw := Wedge(u, v)\nAutoLabel All",
}
PANELS = [(name, sx.penrose(name, sub + "\n", x=20 + 650 * i, y=140, seed=3), 20 + 650 * i)
          for i, (name, sub) in enumerate(SUBSTANCES.items())]
settle = sx.Value(0.0)


def panels():
    sx.text("bundled domains for discrete differential geometry", 40, 60, 26, th.ink)
    for name, D, x in PANELS:
        sx.rect(x, 140, 640, 440, radius=12, fill=th.panel, stroke=th.grid, opacity=80)
        sx.text(f'sx.penrose("{name}", substance)', x + 16, 168, 15, th.sky)
        D.settle(settle())


sx.background(th.bg)
sx.add(panels)
sx.play(settle.to(1.0), duration=4, ease="out_cubic", label="settle")
sx.wait(2)
sx.Anim("penrose_ddg_domains", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
