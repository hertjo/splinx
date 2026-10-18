"""More animations: creation and its reverse, growth, rotation, indications (captured drawings, no engine)."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import _lengths, capture
from splinx.transitions import Sequence


def drawn(q, s):
    return capture(lambda: q.at(s)).items


def length(items):
    return sum(_lengths(sg).sum() for it in items for sg, _ in it.subs)


def square():
    sx.rect(0, 0, 40, 40, fill="#0500b5", stroke="#000000")


def test_create_grows_every_outline_filled_and_stays():
    q = Sequence().play(sx.Create(square), duration=1, ease="linear").wait(1)
    half, = drawn(q, 0.5)
    assert length([half]) == pytest.approx(80, abs=0.5), "half the outline"
    assert half.look["fill"] == "#0500b5" and half.look["stroke"] == "#000000", "its own look, filled as it goes"
    assert length(drawn(q, 1.5)) == pytest.approx(160, abs=0.5), "whole, and still there"


def test_create_with_lag_goes_shape_after_shape():
    two = lambda: (sx.rect(0, 0, 10, 10), sx.rect(20, 0, 10, 10))  # noqa: E731
    q = Sequence().play(sx.Create(two, lag=1), duration=1, ease="linear")
    early = drawn(q, 0.25)
    assert len(early) == 1 and length(early) == pytest.approx(20, abs=0.5), "the second hasn't started"
    assert length(drawn(q, 0.75)) == pytest.approx(60, abs=0.5), "the first whole, the second half"


def test_uncreate_and_unwrite_run_backwards_and_leave_nothing():
    q = Sequence().add(square).play(sx.Uncreate(square), duration=1, ease="linear").wait(1)
    assert length(drawn(q, 0.25)) == pytest.approx(120, abs=0.5)
    assert drawn(q, 1.5) == [], "gone"
    q = Sequence().add(square).play(sx.Unwrite(square), duration=1, ease="linear").wait(1)
    fills = [it for it in drawn(q, 0.25) if it.look["fill"] == "#0500b5"]
    assert fills and 0 < fills[0].look["opacity"] < 100, "the fill fades first"
    assert drawn(q, 1.5) == []
    two = lambda: (sx.rect(0, 0, 10, 10, fill="#000000", stroke=None), sx.rect(20, 0, 10, 10, fill="#ff0000", stroke=None))  # noqa: E731
    q = Sequence().add(two).play(sx.Unwrite(two, lag=1), duration=1, ease="linear")
    left = [it.look["fill"] for it in drawn(q, 0.3) if it.look["fill"] and it.look.get("opacity", 100) == 100]
    assert left == ["#000000"], "the last shape goes first"
