"""examples/fourier_lines.py: one closed walk over a few lines, and the stages it reports."""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "examples"))
import fourier_lines as FL  # noqa: E402


def drawing():
    S = FL.S
    sk = np.zeros((S, S), bool)
    sk[300, 200:400] = True            # two strokes, a gap apart
    sk[300, 420:600] = True
    sk[500:700, 500] = True            # one further away
    sk[640, 640:643] = True            # a short strand: dropped
    face = np.zeros((S, S), bool)
    outline = np.c_[np.linspace(150, 850, 200), np.full(200, 900.0)]
    return [outline], [], [], sk, face


def test_one_walk_is_closed_and_covers_every_line():
    st = {}
    W = FL.one_walk(*drawing(), stages=st)
    assert np.hypot(*(W[0] - W[-1])) < 1e-6          # closed
    for y, x0, x1 in ((300, 200, 400), (300, 420, 600)):
        on = (np.abs(W[:, 1] - y) < 2) & (W[:, 0] > x0 + 5) & (W[:, 0] < x1 - 5)
        assert on.any()
    assert len(st["kind"]) == len(W) - 1
    assert set(np.unique(st["kind"])) <= {0, 1, 2}
    assert (st["kind"] == 2).any()                     # the lines are joined by links
    assert len(st["links"]) == len(st["lines"]) - 1    # a spanning tree
    assert any(len(s) for s in st["short"])            # the short strand was left out
    assert st["curves"] == 1


def test_one_walk_without_stages_is_unchanged():
    a = FL.one_walk(*drawing())
    b = FL.one_walk(*drawing(), stages={})
    assert np.array_equal(a, b)
