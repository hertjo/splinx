"""Star, closure and link of a vertex, as in a discrete differential geometry lecture: one Penrose trio (a
simplicial complex: vertices, edges and triangles built from them) and a Substance written with indexed statements
(``Vertex v_i for i in [0, 5]``, ``Face f_i := MkFace(c, v_i, v_j) for … where j == (i + 1) % 6``). Each panel picks
other simplices: the complex K, the star St(v) (every simplex containing v), its closure Cl St(v) (with all their
faces) and the link Lk(v) = Cl St(v) ∖ St Cl(v). The same seed lays the complex out the same in every panel.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_star_link.py (writes figs/*.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 1440, 520
th = sm.math_theme()
_here = os.path.dirname(os.path.abspath(globals().get("__file__", ".")))
_pkg = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(sx.__file__))), "examples", "diagram")
HERE = next(os.path.join(d, "trios") for d in (_here, _pkg) if os.path.isdir(os.path.join(d, "trios")))
domain, substance, style = (open(os.path.join(HERE, "simplicial" + e)).read() for e in (".domain", ".substance", ".style"))

PICKS = {
    "K": "",
    "St(v)": "Picked(c)\nPicked(s_i) for i in [0, 5]\nPicked(f_i) for i in [0, 5]",
    "Cl St(v)": "Picked(c)\nPicked(v_i) for i in [0, 5]\nPicked(s_i) for i in [0, 5]\nPicked(r_i) for i in [0, 5]\n"
                "Picked(f_i) for i in [0, 5]",
    "Lk(v)": "Picked(v_i) for i in [0, 5]\nPicked(r_i) for i in [0, 5]",
}
PANELS = [(name, sx.penrose(domain, substance + "\n" + extra, style, x=40 + 350 * i, y=120, seed=5))
          for i, (name, extra) in enumerate(PICKS.items())]
TITLES = [r"$K$", r"$\mathrm{St}(v)$", r"$\mathrm{Cl}\,\mathrm{St}(v)$", r"$\mathrm{Lk}(v)$"]
settle = sx.Value(0.0)
shown = sx.Value(0.0)


def titles():
    sx.text("star, closure and link of a vertex", 40, 60, 24, th.ink)
    for i, (name, _) in enumerate(PANELS):
        a = min(max(shown() - i, 0.0), 1.0)
        if a <= 0:
            continue
        x = 40 + 350 * i + 160
        sx.tex(TITLES[i], x, 452, 22, th.sky if i else th.ink, anchor="center")
        if i:
            label = ["", r"\mathrm{St}", r"\mathrm{Cl}", r"\setminus\,\mathrm{St}\,\mathrm{Cl}(v)"][i]
            sx.arrow((x - 225, 270), (x - 140, 270), th.soft, 1.2, head=6)
            sx.tex(f"${label}$", x - 182, 252, 15, th.soft, anchor="center")
    sx.text("simplicial.domain · simplicial.substance · simplicial.style", 40, 500, 12, th.soft)


def complexes():
    for i, (_, D) in enumerate(PANELS):
        if shown() > i:
            D.settle(settle()) if i == 0 else D()


sx.background(th.bg)
sx.add(complexes, titles)
sx.play(shown.to(1.0), settle.to(1.0), duration=2.5, ease="out_cubic", label="the complex")
for k in range(2, 5):
    sx.play(shown.to(float(k)), duration=1.2, ease="out_cubic", label=list(PICKS)[k - 1])
    sx.wait(0.6)
sx.wait(1.5)
sx.Anim("penrose_star_link", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
