"""Equation steps from Python: TransformMatchingTex pairs glyphs exactly as the engine's equation steps do
(equation.match) on forty classic steps, cancel= strikes parts out, Scene.morph / Scene.steps record equation.steps,
and EquationSteps lays a derivation out line under line, lined up on the relation."""
import pytest

from splinx import draw as sx
from splinx.anim import markers
from splinx.anim import persist as p
from splinx.anim.equations import EquationSteps, match_equations
from splinx.anim.morphs import Morph, capture

# The engine's forty classic steps (crates/engine/src/cmd/equation.rs, classic_steps_correspond), as figure labels.
CLASSIC = [
    ("2x + 3 = 7", "2x = 7 - 3"), ("2x = 7 - 3", "2x = 4"), ("2x = 4", r"x = \frac{4}{2}"), (r"x = \frac{4}{2}", "x = 2"),
    ("x + 5 = 12", "x = 12 - 5"), ("x - 4 = 10", "x = 10 + 4"), ("3x = 2x + 5", "3x - 2x = 5"),
    ("5x + 2 = 3x + 10", "5x - 3x = 10 - 2"), (r"\frac{x}{2} = 6", r"x = 6 \cdot 2"),
    (r"\frac{x}{3} + 1 = 5", r"\frac{x}{3} = 5 - 1"), ("4x = 12", r"x = \frac{12}{4}"), (r"x = \frac{12}{4}", "x = 3"),
    ("2(x + 3) = 10", "2x + 6 = 10"), ("2(x + 3) = 10", "x + 3 = 5"), (r"\frac{\cancel{3}x}{\cancel{3}} = 5", "x = 5"),
    (r"\frac{\cancel{2}(x+1)}{\cancel{2}y}", r"\frac{x+1}{y}"), (r"\frac{6x}{3}", "2x"), ("x^2 = 9", r"x = \pm 3"),
    ("x^2 + 6x + 5 = 0", "x^2 + 6x = -5"), ("x^2 + 6x = -5", "x^2 + 6x + 9 = -5 + 9"), ("(x+3)^2 = 4", r"x + 3 = \pm 2"),
    (r"x + 3 = \pm 2", r"x = -3 \pm 2"), ("a^2 - b^2", "(a-b)(a+b)"), ("(a+b)^2", "a^2 + 2ab + b^2"),
    ("y = mx + b", "y - b = mx"), ("y - b = mx", r"\frac{y - b}{m} = x"), (r"\frac{a}{b} = \frac{c}{d}", "ad = bc"),
    (r"e^{i\pi} + 1 = 0", r"e^{i\pi} = -1"), (r"\sin^2\theta + \cos^2\theta = 1", r"\sin^2\theta = 1 - \cos^2\theta"),
    (r"a \cdot b = c", r"b = \frac{c}{a}"), (r"\sqrt{x} = 4", "x = 16"), ("a/b", r"\frac{a}{b}"), (r"\frac{a}{b}", "a/b"),
    ("x + x", "2x"), ("2x + 3x", "5x"), ("a + b = c", "c = a + b"), ("x^2 + 2x + 1", "(x + 1)^2"), ("-x = 5", "x = -5"),
    (r"4x \le 12", r"x \le 3"), ("-2x > 6", "x < -3"),
]
COPIES = {("x + x", "2x"), ("2x + 3x", "5x")}


def label(src, x=40):
    return lambda: sx.tex(f"${src}$", x, 60, 24)


def by_index(m, side, items):
    return {it.meta["index"] for it in items} if side else set()


@pytest.mark.parametrize("a,b", CLASSIC, ids=[f"{a} -> {b}" for a, b in CLASSIC])
def test_python_pairs_glyphs_as_the_engine_does(a, b):
    copies = (a, b) in COPIES
    # copies (as the engine's corpus test turns them on): a forced morph without unmatched, as sx.Transform(force=True)
    m = Morph(label(a), label(b, 260), arc="auto", unmatched=None if copies else "fade", guard=not copies)
    assert m.engine is not None, "both labels traced: the engine's matcher pairs them"
    r = match_equations(f"${a}$", f"${b}$", copies=copies, force=copies)
    want = {(q["a"], q["b"], q["motion"]) for q in r["pairs"] if q["motion"] in ("move", "morph", "split", "merge")}
    got = set()
    for _, _, pr in m.pairs:
        motion = {"out": "merge", "in": "split"}.get(pr.fade)
        same = pr.a.meta["glyph"] == pr.b.meta["glyph"]
        got.add((pr.a.meta["index"], pr.b.meta["index"], motion or ("move" if same else None)))
    # a move or a morph is the engine's call (same symbol, or not): compare indices and copies
    assert {(i, j) for i, j, _ in got} == {(i, j) for i, j, _ in want}
    assert {(i, j, mo) for i, j, mo in got if mo in ("merge", "split")} == {(i, j, mo) for i, j, mo in want if mo in ("merge", "split")}
    assert {it.meta["index"] for it, _ in m.gone} == {q["a"] for q in r["pairs"] if q["motion"] == "fadeOut"}
    assert {it.meta["index"] for it, _ in m.new} == {q["b"] for q in r["pairs"] if q["motion"] == "fadeIn"}
    assert {it.meta["index"] for _, g in m.struck for it in g} == {q["a"] for q in r["pairs"] if q["motion"] == "cancel"}
    assert m.replaced == r["replace"]


def test_cancel_strikes_parts_out_then_the_rest_closes_up():
    a = lambda: sx.tex(r"$\frac{3(x + 2)}{3y}$", 40, 60, 24)  # noqa: E731
    b = lambda: sx.tex(r"$\frac{x + 2}{y}$", 40, 60, 24)  # noqa: E731
    t = sx.TransformMatchingTex(a, b, cancel=["3(", "3y"], strike="#E8590C")
    t.prepare()
    m = t._m
    assert len(m.struck) == 2, "two parts struck, each on its own"
    struck = {it.meta["index"] for _, g in m.struck for it in g}
    texts = [x for _, g in m.struck for x in g]
    assert len(struck) == 4 and all(it.meta["index"] in (0, 1, 7, 8) for it in texts), "3 and ( above, 3 and y below (6: the bar)"
    early = m.items(0.2)
    strikes = [it for it in early if it.look.get("fill") == "#E8590C"]
    assert len(strikes) == 2, "a strike draws across each part"
    assert m.items(0.7) and not [it for it in m.items(0.7) if it.look.get("fill") == "#E8590C"], "struck parts are gone"
    # the rest waits until the struck parts are nearly gone
    still = [pr for _, _, pr in m.pairs if pr.a.meta["index"] == 3]
    assert still and m.items(0.5)
    # \cancel in the source: shown struck at rest, the strikes are there from the start of the transition
    c = lambda: sx.tex(r"$\frac{\cancel{3}(x + 2)}{\cancel{3}y}$", 40, 60, 24)  # noqa: E731
    k = sx.TransformMatchingTex(c, b)
    k.prepare()
    assert len(k._m.struck) == 2 and k._m.engine["marked"]
    assert len([it for it in k._m.items(0.01) if it.subs]) >= len(k._m.a.items) + 2


def test_plain_text_still_pairs_in_the_figure_package():
    a = lambda: sx.text("area = w h", 40, 60, 20)  # noqa: E731
    b = lambda: sx.text("A = w h", 40, 60, 20)  # noqa: E731
    m = Morph(a, b, unmatched="fade")
    assert m.engine is None and m.pairs


def test_scene_steps_record_equation_steps(tmp_path):
    with p.Scene("steps", 400, 160, out=str(tmp_path)) as sc:
        s = sx.session()
        eq = s.ex("equation.create", latex="3x + 5 = 20", x=60, y=90, size=28)["id"]
        sc.mark("solve")
        sc.wait(0.5)
        sc.steps(eq, ["3x = 20 - 5", {"latex": "3x = 15", "duration": 0.6}], duration=1.0, wait=0.5)
        sc.morph(eq, r"x = \frac{15}{3}", 1.2, at_word="solve", hints={"3x": "x"}, stagger=0.0)
        sc.commit()
        steps = [s.ex("equation.stepOptions", id=eq, t=t) for t in (1.5, 2.6)]
        assert [st["latex"] for st in steps] == ["3x = 20 - 5", "3x = 15"]
        assert steps[1]["options"]["duration"] == 0.6
        # a step on a marker: it starts there and follows it when it moves
        word = s.ex("equation.stepOptions", id=eq, t=1.2)
        assert word["word"]["at"] == "solve" and word["word"]["start"]
        assert word["options"]["hints"] == [{"a": "3x", "b": "x"}]
        markers.set("solve", 4.0)
        assert s.ex("equation.stepOptions", id=eq, t=5.2)["latex"] == r"x = \frac{15}{3}"


def test_equation_steps_line_up_on_the_relation():
    D = EquationSteps([r"3x + 5 = 20", r"3x = 20 - 5", r"x = 5", r"= 5"], 200, 60, 24)
    eqs = []
    for k in range(len(D)):
        d = capture(D[k])
        flat = [it for it in d.items if abs((it.bbox()[2] - it.bbox()[0]) - 15.7) < 0.5 and it.bbox()[3] - it.bbox()[1] < 8]
        eqs.append(flat[0].bbox()[0])
    assert max(eqs) - min(eqs) < 1.0, f"the equals signs line up: {eqs}"
    ys = [D.position(k)[1] for k in range(len(D))]
    assert ys == sorted(ys) and ys[1] - ys[0] == pytest.approx(1.7 * 24)
    step = D.step(1)
    assert step.copy, "below: the line above stays and a copy becomes the next"
    step.prepare()
    assert step._m.engine is not None and not step._m.gone
    R = EquationSteps(D.lines, 200, 60, 24, mode="rewrite")
    assert R.position(2)[1] == 60 and not R.step(2).copy
    with pytest.raises(ValueError):
        EquationSteps([], 0, 0)
    with pytest.raises(IndexError):
        D.step(0)
