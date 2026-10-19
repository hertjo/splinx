"""Easings and sequences: play / wait / add / remove on a timeline, played by sx.Anim."""
import json

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.transitions import EASINGS, Animate, Sequence, ease


@pytest.mark.parametrize("name", list(EASINGS))
def test_easings_start_at_zero_and_end_where_they_should(name):
    f = ease(name)
    assert f(0) == pytest.approx(0, abs=1e-9)
    ends = {"there_and_back": 0, "there_and_back_with_pause": 0, "wiggle": 0, "not_quite_there": 0.7,
            "exponential_decay": 1 - np.exp(-10)}
    assert f(1) == pytest.approx(ends.get(name, 1), abs=1e-9)
    assert f(-3) == f(0) and f(7) == f(1), "progress is clamped"


def test_easing_shapes():
    u = np.linspace(0, 1, 101)
    smooth = [ease("smooth")(x) for x in u]
    assert all(b >= a for a, b in zip(smooth, smooth[1:])), "smooth is monotonic"
    assert smooth[1] < 0.001 and smooth[50] == pytest.approx(0.5), "slow start, symmetric"
    assert max(ease("back")(x) for x in u) > 1.05, "back overshoots"
    assert ease("there_and_back")(0.5) == pytest.approx(1)
    assert ease(lambda x: x * x)(0.5) == 0.25
    with pytest.raises(ValueError, match="unknown easing 'wobble'"):
        ease("wobble")


def test_named_easing_families():
    u = np.linspace(0, 1, 201)
    at = lambda name: np.array([ease(name)(x) for x in u])  # noqa: E731
    for fam in ("sine", "quad", "cubic", "quart", "quint", "expo", "circ"):
        i, o, io = at(f"in_{fam}"), at(f"out_{fam}"), at(f"in_out_{fam}")
        assert np.all(np.diff(i) >= -1e-12) and np.all(np.diff(o) >= -1e-12), fam
        assert i[50] < 0.25 < o[50], f"{fam}: in starts slowly, out quickly"
        assert io[100] == pytest.approx(0.5) and np.allclose(io, 1 - io[::-1]), f"{fam}: in_out is symmetric"
    assert at("in_back").min() < -0.05 and at("out_back").max() > 1.05, "back goes past the ends"
    assert at("out_elastic").max() > 1.05 and at("in_elastic").min() < -0.05
    b = at("out_bounce")
    assert b.max() <= 1 + 1e-9 and np.sum(np.diff(np.sign(np.diff(b))) != 0) >= 3, "bounces, never above 1"
    assert at("running_start").min() < -0.05, "backs up first"
    assert at("rush_into")[100] < 0.5 < at("rush_from")[100]
    assert at("lingering")[160] == pytest.approx(1) and at("not_quite_there").max() == pytest.approx(0.7)
    w = at("wiggle")
    assert w.min() < -0.3 and w.max() > 0.3
    assert at("there_and_back_with_pause")[100] == 1


def test_squish_runs_an_easing_inside_a_window():
    f = sx.squish("linear", 0.25, 0.75)
    assert [f(x) for x in (0, 0.25, 0.5, 0.75, 1)] == [0, 0, 0.5, 1, 1]
    g = sx.squish("smooth", 0.5, 0.5)
    assert (g(0.4), g(0.6)) == (0, 1)


def log_draw(log, name):
    return lambda: log.append(name)


def test_sequence_timing_segments_and_what_is_on_screen():
    log = []
    a, b = log_draw(log, "a"), log_draw(log, "b")
    q = Sequence()
    q.add(a)
    q.play(Animate(lambda u: log.append(f"move {u:.2f}")), duration=2, ease="linear", label="move")
    q.wait(0.5)
    q.add(b).remove(a)
    q.play(Animate(lambda u: log.append(f"fade {u:.2f}"), persist=False), duration=1)
    assert q.duration == 3.5
    assert q.segments == [{"label": "move", "start": 0, "end": 2}, {"label": "wait", "start": 2, "end": 2.5},
                          {"label": "Animate", "start": 2.5, "end": 3.5}]

    def at(s):
        log.clear()
        q.at(s)
        return list(log)

    assert at(0) == ["a", "move 0.00"]
    assert at(1) == ["a", "move 0.50"]
    assert at(2.2) == ["a", "move 1.00"], "an Animate leaves its last moment on screen"
    assert at(3.0) == ["move 1.00", "b", "fade 0.50"]
    assert at(3.5) == at(99) == ["move 1.00", "b"], "after the end: the final picture"


def test_lag_staggers_animations_in_one_play():
    log = {}
    q = Sequence().play(*[Animate(lambda u, i=i: log.__setitem__(i, u), persist=False) for i in range(3)],
                        duration=1, ease="linear", lag=0.5)
    q.at(0.25)
    assert log[0] == pytest.approx(0.5) and log[1] == 0 and log[2] == 0
    q.at(0.75)
    assert log[0] == 1 and log[1] == pytest.approx(1) and log[2] == pytest.approx(0.5)


def test_play_checks_its_arguments():
    with pytest.raises(TypeError, match="takes animations"):
        Sequence().play(lambda: None)
    with pytest.raises(ValueError):
        Sequence().wait(-1)


def test_module_level_functions_build_the_default_sequence(tmp_path):
    sx.sequence(reset=True)
    dot = lambda: sx.circle(20, 20, 5, fill="#0500b5", stroke=None)
    sx.add(dot)
    sx.play(sx.Animate(lambda u: sx.rect(10 + 100 * u, 40, 10, 10, fill="#000000", stroke=None)), duration=1)
    sx.wait(1)
    a = sx.Anim("seq", 200, 80)
    assert a.scene is sx.sequence() and a.duration == 2 and a.loop is False
    assert a.t(a.n_frames(), a.n_frames()) == 1, "the last frame shows the end"
    assert sx.Anim("x", 1, 1, lambda t: None).duration == 4, "plain scenes keep their defaults"
    sx.use(Session())
    sx.OUT = str(tmp_path)
    try:
        a.web(keyframes=5)
        data = json.loads((tmp_path / "seq.json").read_text())
        first, second = data["slots"]
        assert "d" in first and "tmpl" in second, "the dot stays, the square moves"
        assert second["nums"][-1] == second["nums"][2], "the square stops at the end of its play"
        frames = a.record(5)
        assert frames == a.record(5), "frames are deterministic"
    finally:
        sx.session().close()
        sx._S = None
        sx.sequence(reset=True)


def test_z_orders_drawings_and_their_animations():
    log = []
    a, b, c = log_draw(log, "a"), log_draw(log, "b"), log_draw(log, "c")
    q = Sequence()
    q.add(a, z=2).add(b).add(c, z=-1)
    q.wait(1)
    log.clear()
    q.at(0.5)
    assert log == ["c", "b", "a"], "by z, whenever added"
    from splinx.morph import capture
    top = lambda: sx.rect(0, 0, 10, 10, fill="#ff0000", stroke=None)  # noqa: E731
    low = lambda: sx.rect(0, 0, 10, 10, fill="#0000ff", stroke=None)  # noqa: E731
    q2 = Sequence().add(top, z=5).play(sx.FadeIn(low), duration=1)
    fills = [it.look["fill"] for it in capture(lambda: q2.at(0.5)).items]
    assert fills == ["#0000ff", "#ff0000"], "fading in below the drawing with the higher z"
    fills = [it.look["fill"] for it in capture(lambda: q2.at(1.5)).items]
    assert fills == ["#0000ff", "#ff0000"], "and staying there"
    q2.add(low, z=9).wait(1)
    fills = [it.look["fill"] for it in capture(lambda: q2.at(2.5)).items]
    assert fills == ["#ff0000", "#0000ff"], "added again with a higher z: raised from then on"
    fills = [it.look["fill"] for it in capture(lambda: q2.at(0.5)).items]
    assert fills == ["#0000ff", "#ff0000"], "but not before"


def test_background_is_under_everything(tmp_path):
    from splinx.morph import capture
    q = Sequence()
    q.add(lambda: sx.circle(10, 10, 5, fill="#ff0000", stroke=None))
    q.background("#000000")
    q.size = (100, 50)
    q.wait(1)
    items = capture(lambda: q.at(0.5)).items
    assert items[0].look["fill"] == "#000000" and items[0].bbox() == (0, 0, 100, 50)
    assert items[1].look["fill"] == "#ff0000"
