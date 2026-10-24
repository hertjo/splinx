"""A five-slide mini-lecture: what a matrix does to the plane, its eigenvectors, the SVD, and how optimal transport
moves one cloud onto another. Each sx.slide mark begins a slide; a presentation plays one slide per click and holds
its last frame; the last slide is an idle loop (loop=True), going back and forth while it is shown.

Run from the app's Script panel to see the slides on the timeline (View › Present, F5, presents them), or:
    python -m splinx slides examples/anim/slides.py --html --pdf --beamer figs
for the HTML presentation, a PDF with a page per slide and the frames and \\janim call for a Beamer deck.
"""
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))


def caption(text):
    return lambda: sx.tex(text, 16, H - 14, 11, t.soft, bg=t.bg)


# 1. a linear map moves the whole grid
L = sm.LinearMap(P, det=False, labels=False, cell=False)
cap = caption(r"$1.\ A = \begin{pmatrix} 2 & 1 \\ 1 & 2 \end{pmatrix}$ moves every point")
sx.background(t.bg)
sx.slide("a linear map")
sx.play(sx.FadeIn(L), sx.FadeIn(cap), duration=0.8)
sx.play(L.to([[2, 1], [1, 2]]), duration=2.0)
sx.wait(0.3)

# 2. two lines stay put: the eigenvectors
sx.slide("eigenvectors")
cap2 = caption(r"$2.$ two lines stay put: $Av = \lambda v$, $\lambda = 3, 1$")
sx.play(sx.FadeOut(cap), sx.FadeIn(cap2), L.show_eigen(), duration=1.5)
sx.wait(0.3)

# 3. any matrix: rotate, stretch, rotate
sx.slide("SVD")
cap3 = caption(r"$3.$ any matrix: $A = U \Sigma V^\top$, rotate, stretch, rotate")
sx.play(sx.FadeOut(cap2), sx.FadeIn(cap3), L.hide_eigen(), L.reset(), duration=1.2)
S = sm.SVD(L, [[1, 2], [-0.5, 1.5]], 14, 50, size=11)
sx.play(sx.FadeIn(S), duration=0.5)
for step in S.steps():
    sx.play(step, duration=1.4)
sx.wait(0.3)

# 4. transport: the optimal plan pairs a crescent with a ring
sx.slide("transport plan")
crescent = sp.Cloud.crescent(240, 1.25, center=(-2.1, 0.0), seed=4)
ring = sp.Cloud.ring(240, 1.1, 0.05, center=(2.1, 0.0), seed=5)
plan = sp.ot_exact(crescent, ring)
lines = sp.CouplingLines(P, plan, progress=0.0)
mc = sp.McCann(P, plan, r=1.5)
ghost = lambda: (sp.particles(P, crescent.x, r=1.2, color=t.sky, opacity=35),   # noqa: E731
                 sp.particles(P, ring.x, r=1.2, color=t.violet, opacity=35))
cap4 = caption(r"$4.$ optimal transport: the plan's lines never cross")
sx.play(sx.FadeOut(S), sx.FadeOut(L), sx.FadeOut(cap3), sx.FadeIn(cap4), sx.FadeIn(ghost), duration=1.0)
sx.add(lines, mc)
sx.play(lines.grow(), duration=1.8)
sx.play(lines.fade(0.3), duration=0.5)

# 5. displacement interpolation, as an idle loop: there and back while the slide is shown (its page in the PDF,
# its overlay in Beamer: the middle of the loop, the ring)
sx.slide("displacement", loop=True)
sx.play(mc.to(1.0), duration=2.6, ease="in_out")
sx.wait(0.6)
sx.play(mc.to(0.0), duration=2.6, ease="in_out")

a = sx.Anim("slides", W, H, fps=25)
a.web(slides=True)   # from the app's Script panel: also its timeline, with the slides
