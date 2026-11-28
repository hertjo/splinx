"""Morphs between equations make sense: a rewrite morphs, two different statements replace one another, and the
layout check tells the script which morphs it turned into replacements."""
import numpy as np

from splinx import check
from splinx import draw as sx
from splinx.anim.morphs import Morph, carried, capture


def eq(s):
    return lambda: sx.tex(s, 300, 60, 28, anchor="center")


MODEL = r"$y_i = \beta_0 + \beta_1 x_i + \varepsilon_i$"
ESTIMATOR = r"$\hat\beta = \arg\min_\beta \sum_i \left(y_i - \beta_0 - \beta_1 x_i\right)^2 = (X^\top X)^{-1} X^\top y$"


def test_a_rewrite_morphs_and_a_new_statement_replaces():
    step = Morph(eq(r"$2x + 3 = 7$"), eq(r"$2x = 7 - 3$"), guard=True)
    assert not step.replaced and step.carry > 0.5 and step.pairs
    prior = Morph(eq(r"$p(\beta \mid y) \propto p(y \mid \beta)$"), eq(r"$p(\beta \mid y) \propto p(y \mid \beta)\, p(\beta)$"),
                  guard=True)
    assert not prior.replaced, "adding a term is a rewrite"
    new = Morph(eq(r"$x^2 + 6x + 5 = 0$"), eq(r"$E = mc^2$"), guard=True)
    assert new.replaced and not new.pairs and new.carry < 0.5
    # the engine's carry also counts the variables both share (of all they have): a model and its estimator share
    # y, beta and x, so the estimator is morphed from the model (the 40 classic steps need this; see equation.match)
    assert not Morph(eq(MODEL), eq(ESTIMATOR), guard=True).replaced
    q = Morph(eq(r"$y_t = \;?$"), eq(r"$y_t = \tau + f_1(x_{1,t}) + f_2(x_{2,t}) + \varepsilon_t$"), guard=True)
    assert q.replaced, "a question and its answer"


def test_replacement_lifts_the_old_and_raises_the_new():
    m = Morph(eq(MODEL), eq(r"$E = mc^2$"), guard=True)
    a0 = np.mean([it.center()[1] for it in m.a.items])
    mid = m.items(0.5)
    assert len(mid) == len(m.a.items) + len(m.b.items)
    gone = mid[:len(m.a.items)]
    assert np.mean([it.center()[1] for it in gone]) < a0, "the old equation lifts"
    assert [it.points().tolist() for it in m.items(1.0)] == [it.points().tolist() for it in m.b.items]


def test_without_the_guard_or_with_parts_paired_it_morphs():
    assert not Morph(eq(MODEL), eq(ESTIMATOR)).replaced
    assert not Morph(eq(MODEL), eq(ESTIMATOR), guard=True, match={r"\beta_1": r"\beta_1"}).replaced
    assert not Morph(eq(MODEL), eq(ESTIMATOR), guard=True, shapes=True).replaced


def test_carried_only_judges_equations():
    shapes = capture(lambda: (sx.circle(10, 10, 5), sx.rect(0, 0, 4, 4), sx.circle(30, 30, 2)))
    assert carried(shapes, shapes) is None
    assert carried(capture(eq(MODEL)), capture(eq(MODEL))) == 1.0


def test_transform_reports_it_to_the_layout_check():
    a, b = eq(r"$x^2 + 6x + 5 = 0$"), eq(r"$E = mc^2$")
    T = sx.Transform(a, b)
    T.prepare()
    check.begin(600, 120)
    T._m.items(0.5)
    assert any("different equations" in m for m in check.report())
    F = sx.Transform(a, b, force=True)
    F.prepare()
    assert not F._m.replaced, "force=True morphs anyway"
    check.begin(600, 120)
    G = sx.TransformMatchingTex(eq(r"$2x + 3 = 7$"), eq(r"$2x = 7 - 3$"))
    G.prepare()
    G._m.items(0.5)
    assert not any("different equations" in m for m in check.report())
