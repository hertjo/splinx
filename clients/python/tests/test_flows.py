"""Stream lines and the flow along them."""
import numpy as np

from splinx import draw as sx
from splinx.flows import streamlines
from splinx.morph import capture
from splinx.transitions import Sequence


def test_stream_lines_follow_the_field_and_fill_the_window():
    P = sx.Plot(0, 0, 200, 200, (-1, 1), (-1, 1))
    lines = streamlines(P, lambda x, y: (-y, x))
    assert len(lines) > 5
    for L in lines:  # circles about the centre: the radius stays put along a line
        r = np.hypot(L[:, 0] - 100, L[:, 1] - 100)
        assert r.max() - r.min() < 0.06 * r.mean() + 1
    A = np.concatenate(lines)
    assert A[:, 0].min() >= 0 and A[:, 0].max() <= 200
    sparse, dense = streamlines(P, lambda x, y: (np.ones_like(x), 0 * y), 0.5), streamlines(P, lambda x, y: (np.ones_like(x), 0 * y), 1.5)
    assert len(dense) > len(sparse), "density spaces them"
    assert streamlines(P, lambda x, y: (0 * x, 0 * y)) == [], "no field, no lines"
    again = streamlines(P, lambda x, y: (-y, x))
    assert len(again) == len(lines) and np.allclose(again[0], lines[0]), "deterministic"


def test_flow_runs_streaks_and_leaves_nothing():
    P = sx.Plot(0, 0, 200, 200, (-1, 1), (-1, 1))
    q = Sequence().play(sx.Flow(P, lambda x, y: (np.ones_like(x), 0 * y), lines=True), duration=1, ease="linear").wait(1)
    mid = capture(lambda: q.at(0.5)).items
    assert len(mid) >= 2, "faint lines and streaks"
    assert capture(lambda: q.at(1.5)).items == []
    drawn = capture(lambda: P.streamlines(lambda x, y: (-y, x))).items
    assert drawn and drawn[0].look["stroke"] == "#3B5BDB"
