"""When an equation should morph and when it shouldn't. A rewrite morphs: solving 2x + 3 = 7 step by step, the
symbols that stay glide and only the new ones fade in. Adding a term morphs: the posterior is the likelihood with a
prior. A new statement doesn't: the least-squares estimator follows from the linear model, so it is written below it,
as a derivation; and an sx.Transform between the two is shown as one replacing the other.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/morph_rules.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()


def eq(s, y=250, size=36, col=None):
    return lambda: sx.tex(s, W / 2, y, size, color=col or t.ink, anchor="center")


def caption(s):
    return lambda: sx.text(s, 40, 60, 18, t.sky)


# 1. a rewrite: each step keeps what it can
steps = [eq(r"$2x + 3 = 7$"), eq(r"$2x = 7 - 3$"), eq(r"$2x = 4$"), eq(r"$x = 2$")]
c1 = caption("a rewrite morphs: what stays glides, what is new fades in")
sx.background(t.bg)
sx.play(sx.FadeIn(c1), sx.Write(steps[0]), duration=1.2, label="rewrite")
for a, b in zip(steps, steps[1:]):
    sx.wait(0.6)
    sx.play(sx.TransformMatchingTex(a, b), duration=1.2)
sx.wait(1)
sx.play(sx.FadeOut(steps[-1]), sx.FadeOut(c1), duration=0.6)

# 2. adding a term
like = eq(r"$p(\beta \mid y) \;\propto\; p(y \mid \beta)$")
post = eq(r"$p(\beta \mid y) \;\propto\; p(y \mid \beta)\; p(\beta)$")
c2 = caption("adding a term morphs: only the prior is new")
sx.play(sx.FadeIn(c2), sx.Write(like), duration=1.2, label="add a term")
sx.wait(0.6)
sx.play(sx.TransformMatchingTex(like, post), duration=1.2)
sx.wait(1.2)
sx.play(sx.FadeOut(post), sx.FadeOut(c2), duration=0.6)

# 3. a new statement: a derivation, not a melt
model = eq(r"$y_i = \beta_0 + \beta_1 x_i + \varepsilon_i$", y=200)
est = eq(r"$\hat\beta = \arg\min_\beta \sum_i \left(y_i - \beta_0 - \beta_1 x_i\right)^2 = (X^\top X)^{-1} X^\top y$", y=320,
         size=30, col=t.lilac)
arrow = lambda: sx.arrow((W / 2, 228), (W / 2, 286), t.soft, 1.6)  # noqa: E731
c3 = caption("a new statement is written below: it follows from the first")
sx.play(sx.FadeIn(c3), sx.Write(model), duration=1.2, label="derivation")
sx.wait(0.6)
sx.play(sx.GrowArrow(arrow), duration=0.6)
sx.play(sx.Write(est), duration=1.8)
sx.wait(1.5)
sx.play(sx.FadeOut(est), sx.FadeOut(arrow), sx.FadeOut(c3), duration=0.6)

# and what sx.Transform does with two different statements: one replaces the other
c4 = caption("sx.Transform between different equations: one replaces the other")
est2 = eq(r"$\hat\beta = (X^\top X)^{-1} X^\top y$", y=200, size=36, col=t.lilac)
sx.play(sx.FadeIn(c4), duration=0.5, label="replacement")
sx.play(sx.Transform(model, est2), duration=1.4)
sx.wait(1.5)
sx.Anim("morph_rules", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
