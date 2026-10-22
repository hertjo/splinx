"""Live dependencies: updated values integrate step by step from the start (the same at any frame rate, in any
order), read other values as they were, and drawings follow them; trackers by / set; the scene clock."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import capture
from splinx.transitions import Sequence


def centre(q, t):
    it = capture(lambda: q.at(t)).items[-1]
    return it.center()


def test_an_updated_value_integrates_with_dt_whatever_the_frame_order():
    q = Sequence()
    v = sx.updated(0.0, lambda s, dt: s + dt)        # the time itself, by steps
    seen = []
    q.add(lambda: seen.append(v()))
    q.wait(3)
    for t in (2.5, 0.5, 1.234, 2.5):
        capture(lambda: q.at(t))
    assert seen == pytest.approx([2.5, 0.5, 1.234, 2.5], abs=1e-9), "any moment, any order: the same"
    decay = sx.updated(1.0, lambda s, dt: s - 2 * s * dt, dt=0.001)
    assert decay.at(1.0) == pytest.approx(np.exp(-2), rel=5e-3), "a real integration (Euler, small steps)"
    late = sx.updated(5.0, lambda s, dt: s + dt, start=1.0)
    assert late.at(0.5) == 5.0 and late.at(1.5) == pytest.approx(5.5)


def test_followers_read_the_values_of_their_own_moment():
    q = Sequence()
    target = sx.ValueTracker(0.0)
    follow = sx.updated(0.0, lambda p, dt: p + (target() - p) * min(1.0, 8 * dt))
    q.add(sx.always_redraw(lambda: sx.circle(100 * follow(), 10, 2, fill="#1EAAF3", stroke=None)))
    q.wait(1).play(target.to(1), duration=0.01).wait(2)
    assert centre(q, 0.9)[0] == pytest.approx(0, abs=1e-6), "nothing to chase before the target moves"
    mid, end = centre(q, 1.2)[0], centre(q, 2.9)[0]
    assert 50 < mid < 95 and end == pytest.approx(100, abs=0.5), "it chases, lagging, then arrives"
    assert centre(q, 1.2)[0] == pytest.approx(mid), "scrubbing back gives the same picture"


def test_trackers_add_set_and_the_clock():
    q = Sequence()
    x = sx.ValueTracker(1.0)
    seen = []
    q.add(lambda: seen.append((round(sx.now(), 6), x.get_value())))
    q.play(x.by(2), duration=1, ease="linear").play(x.set(10), duration=0).play(x.by(-1), duration=1, ease="linear")
    for t in (0.5, 1.0, 1.5, 1.999):
        capture(lambda: q.at(t))
    assert seen[0] == (0.5, pytest.approx(2.0)) and seen[1][1] == pytest.approx(10.0, abs=1e-6)
    assert seen[2] == (1.5, pytest.approx(9.5)) and seen[3][1] == pytest.approx(9.001, abs=1e-3)
    assert sx.ValueTracker is sx.Value


def test_updated_values_stay_cheap_per_frame():
    import time
    q = Sequence()
    th = sx.updated((1.0, 0.0), lambda s, dt: s + dt * np.array([s[1], -9.81 * np.sin(s[0])]), dt=0.005)
    q.add(lambda: sx.circle(50 + 40 * np.sin(th()[0]), 50, 3))
    q.wait(10)
    t0 = time.perf_counter()
    for k in range(250):
        capture(lambda: q.at(k / 25))
    per = (time.perf_counter() - t0) / 250
    assert per < 0.01, f"{per * 1000:.2f} ms a frame"
