"""splinx.math.proof: steps recorded as keys in a persistent scene, tied to the words of their narration lines;
Construction.locus."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.anim import keys, markers
from splinx.anim import persist as p
import splinx.math as sm
from splinx.math.proof import _draw_on_dash, _wrap


def figure():
    G = sm.Construction()
    A, B = G.point(40.0, 200.0, "A"), G.point(240.0, 200.0, "B")
    seg = G.segment(A, B, col="#3B5BDB", w=2.0)
    wedge = G.angle(B, A, G.point(240.0, 100.0), radius=40.0, col="#E8590C", opacity=30)
    return G, A, B, seg, wedge


def test_a_stroke_is_drawn_on_and_hidden_before_its_step(tmp_path):
    with p.Scene("proof-draw", 400, 300, out=str(tmp_path)) as sc:
        G, A, B, seg, wedge = figure()
        pf = sm.Proof(sc, duration=1.0, hold=0.5)
        pf.step(None, show=[A])
        pf.step(None, show=[seg])
        sc.commit()
        (i, L, ap), = pf._placed[id(seg)].parts
        assert L == pytest.approx(200.0)
        dash, gap, start = _draw_on_dash(L)
        assert ap["dash"] == [dash, gap] and dash > L and start - dash > 0 and start + L < dash + gap, \
            "the whole path sits inside the gap at the start, off its edges"
        t1 = 1.5                                         # the second step starts after the first and its hold
        assert keys.value_at(i, "dashOffset", 0.0) == pytest.approx(start)
        assert keys.value_at(i, "dashOffset", t1) == pytest.approx(start)
        mid = keys.value_at(i, "dashOffset", t1 + 0.5)
        assert 0 < mid < start
        assert keys.value_at(i, "dashOffset", t1 + 1.0) == pytest.approx(0.0)


def test_a_translucent_fill_fades_in_to_its_own_opacity(tmp_path):
    with p.Scene("proof-fill", 400, 300, out=str(tmp_path)) as sc:
        G, A, B, seg, wedge = figure()
        pf = sm.Proof(sc, duration=1.0)
        pf.step(None, mark=[wedge])
        sc.commit()
        fills = [i for i, _, ap in pf._placed[id(wedge)].parts if ap.get("fill")]
        assert fills
        for i in fills:
            assert keys.value_at(i, "opacity", 0.0) == 0
            assert keys.value_at(i, "opacity", 3.0) == pytest.approx(30)


def test_steps_follow_the_words_of_their_lines_when_re_voiced(tmp_path):
    with p.Scene("proof-words", 400, 300, out=str(tmp_path)) as sc:
        G, A, B, seg, wedge = figure()
        pf = sm.Proof(sc, duration=0.5)
        pf.given(r"$A$ and $B$", show=[A, B], say="Take two points.")
        pf.step(r"Join them.", show=[seg], say="The segment joins the points.", at="joins")
        pf.qed()
        sc.commit()
        s = sx.session()
        lines = s.ex("narration.list")["lines"]
        assert [ln["text"] for ln in lines] == ["Take two points.", "The segment joins the points."]
        card = pf.cards[1].ids[0]
        word = lambda: next(m["t"] for m in markers.listing(words=True) if m["name"] == "joins")  # noqa: E731
        t = word()
        assert keys.value_at(card, "opacity", t - 0.01) == 0
        assert keys.value_at(card, "opacity", t + 0.6) == pytest.approx(100)
        # the narration is voiced: its lines last twice as long, and the step moves with its word
        markers.from_narration({ln["id"]: 6.0 for ln in lines})
        t2 = word()
        assert t2 > t + 1
        assert keys.value_at(card, "opacity", t2 - 0.01) == 0
        assert keys.value_at(card, "opacity", t2 + 0.6) == pytest.approx(100)


def test_earlier_statements_step_back_and_return_at_the_end(tmp_path):
    with p.Scene("proof-dim", 400, 300, out=str(tmp_path)) as sc:
        G, A, B, seg, wedge = figure()
        pf = sm.Proof(sc, duration=0.5, hold=1.0, dim=40)
        pf.given("Two points.", show=[A, B])
        pf.claim("A segment.", show=[seg], highlight=[])
        pf.step("It joins them.", highlight=[seg])
        pf.qed()
        sc.commit()
        first = pf.cards[0].ids[0]
        assert keys.value_at(first, "opacity", 1.0) == pytest.approx(100)
        assert keys.value_at(first, "opacity", 3.5) == pytest.approx(40)
        assert keys.value_at(first, "opacity", sc.t + 1) == pytest.approx(100), "the proof is complete"
        (i, _, ap), = pf._placed[id(seg)].parts
        w = ap["width"]
        assert keys.value_at(i, "strokeWidth", 0.0) == pytest.approx(w), "its drawn width until highlighted"
        assert max(keys.value_at(i, "strokeWidth", x) for x in np.linspace(3.0, 6.0, 31)) > 2 * w
        assert keys.value_at(i, "strokeWidth", sc.t + 1) == pytest.approx(w)


def test_a_word_that_is_not_in_the_line_is_an_error(tmp_path):
    with p.Scene("proof-word", 400, 300, out=str(tmp_path)) as sc:
        pf = sm.Proof(sc)
        with pytest.raises(ValueError, match="radii"):
            pf.step("x", say="Take two points.", at="radii")
        sc.wait(1.0)


def test_a_scene_finds_a_word_whatever_its_case(tmp_path):
    with p.Scene("case", 300, 160, out=str(tmp_path)) as sc:
        dot = sx.circle(40, 80, 10, fill="#3B5BDB", stroke=None)
        s = sx.session()
        s.ex("narration.add", text="The point and the line.")
        markers.from_narration()
        sc.at_word("the", 2)                       # counted as since() counts: "The" is the first
        sc.play(p.move(dot, dx=100), duration=1.0, ease="linear")
        sc.commit()
        second = [m["t"] for m in markers.listing(words=True) if m["name"].lower() == "the"][1]
        assert keys.value_at(dot, "x", second + 0.5) == pytest.approx(50)


def test_statements_wrap_between_words_never_inside_maths():
    lines = _wrap(r"Triangles $AOP$ and $BOP$ are isosceles, so $\angle OAP = \angle OPA$ and so on.", 17, 150)
    assert len(lines) > 1
    for ln in lines:
        assert ln.count("$") % 2 == 0


@pytest.mark.parametrize("r", [1.0, 2.5])
def test_the_locus_of_the_centroid_on_a_circle_is_a_circle_a_third_the_size(r):
    G = sm.Construction()
    th = sx.Value(0.3)
    O = G.point(0.0, 0.0)
    c = G.circle(O, r)
    A, B, P = G.on(c, np.pi), G.on(c, 0.0), G.on(c, th)
    locus = G.locus(G.centroid(A, B, P), th, 0.1, np.pi - 0.1, n=120)
    runs = locus.value()
    pts = np.array(runs[0])
    assert len(runs) == 1 and len(pts) == 120
    np.testing.assert_allclose(np.hypot(*pts.T), r / 3, atol=1e-12)
    assert th() == 0.3, "the driver is left as it was"
    trace = G.locus(G.centroid(A, B, P), th, 0.1, np.pi - 0.1, n=120, trace=True)
    th._now = 1.0
    grown = np.array(trace.value()[0])
    np.testing.assert_allclose(grown[-1], (A.value() + B.value() + P.value()) / 3, atol=1e-12)
    assert len(grown) < 120


def test_a_locus_breaks_where_the_point_is_undefined():
    G = sm.Construction()
    x = sx.Value(0.0)
    c1 = G.circle(G.point(0.0, 0.0), 1.0)
    c2 = G.circle(G.point(lambda: (x(), 0.0)), 1.0)
    X = G.intersect(c1, c2, 0)          # the circles meet while 0 < |x| <= 2 (at 0 they are the same circle)
    runs = G.locus(X, x, -3.0, 3.0, n=301).value()
    assert len(runs) == 2
    for run in runs:
        q = np.array(run)
        np.testing.assert_allclose(np.hypot(*q.T), 1.0, atol=1e-9)
        assert np.abs(q[:, 0]).max() <= 1.0 + 1e-9
