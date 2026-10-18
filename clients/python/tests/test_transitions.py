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
    assert f(1) == pytest.approx(0 if name == "there_and_back" else 1, abs=1e-9)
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
