"""Layout helpers: groups, rows, columns, grids, beside, aligned, at an edge (captured drawings, no engine)."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx import check
from splinx.morph import capture
from splinx.transitions import Sequence, Value


def box(fn):
    return np.round(capture(fn).bbox(), 3)


def rect(w, h, x=0, y=0):
    return lambda: sx.rect(x, y, w, h, fill="#000000", stroke=None)


def test_shift_scale_rotate_move_to():
    a = rect(20, 10)
    assert list(box(sx.shift(a, 5, 7))) == [5, 7, 25, 17]
    assert list(box(sx.scale(a, 2))) == [-10, -5, 30, 15]
    assert list(box(sx.scale(a, 2, about="top left"))) == [0, 0, 40, 20]
    assert list(box(sx.rotate(a, 90))) == pytest.approx([5, -5, 15, 15], abs=1e-6)
    assert list(box(sx.move_to(a, (100, 100)))) == [90, 95, 110, 105]
    assert list(box(sx.move_to(a, (100, 100), anchor="top left"))) == [100, 100, 120, 110]
    assert list(box(sx.move_to(a, rect(10, 10, 50, 50)))) == [45, 50, 65, 60], "onto another drawing's centre"


def test_next_to_and_align_to():
    t, a = rect(40, 40, 100, 100), rect(20, 10)
    assert list(box(sx.next_to(a, t, "right", buff=5))) == [145, 115, 165, 125]
    assert list(box(sx.next_to(a, t, "left", buff=5, align="top"))) == [75, 100, 95, 110]
    assert list(box(sx.next_to(a, t, "below", buff=2, align="left"))) == [100, 142, 120, 152]
    assert list(box(sx.next_to(a, t, "above"))) == [110, 84, 130, 94]
    assert list(box(sx.next_to(a, (0, 0, 10, 10), "right", buff=0))) == [10, 0, 30, 10], "next to a box"
    assert list(box(sx.align_to(a, t, "right"))) == [120, 0, 140, 10]
    assert list(box(sx.align_to(a, t, "bottom"))) == [0, 130, 20, 140]
    assert list(box(sx.align_to(a, t, "center x"))) == [110, 0, 130, 10]


def test_to_edge_uses_the_canvas(monkeypatch):
    monkeypatch.setattr(check, "_canvas", (300, 200))
    a = rect(20, 10, 50, 50)
    assert list(box(sx.to_edge(a, "top"))) == [50, 10, 70, 20]
    assert list(box(sx.to_edge(a, "bottom right", buff=0))) == [280, 190, 300, 200]
    assert list(box(sx.to_edge(a, "left", canvas=(10, 10)))) == [10, 50, 30, 60]


def test_arrange_rows_columns_and_centres():
    a, b, c = rect(10, 10), rect(20, 30), rect(10, 20)
    row = sx.arrange(a, b, c, buff=5)
    assert [list(box(f)) for f in row] == [[0, 0, 10, 10], [15, -10, 35, 20], [40, -5, 50, 15]]
    col = sx.arrange(a, b, direction="below", buff=4, align="left")
    assert list(box(col[1])) == [0, 14, 20, 44]
    centred = sx.arrange(a, b, c, buff=5, at=(100, 100))
    whole = box(sx.group(*centred))
    assert list(whole) == [75, 85, 125, 115], "the whole row centred on at"
    assert sx.arrange() == ()


def test_grid_cells():
    cells = sx.grid([rect(10, 10), rect(20, 10), rect(10, 20), rect(10, 10)], cols=2, buff=2)
    # cells 20 × 20, top-left at the first drawing's (0, 0)
    assert [list(box(f)) for f in cells] == [[5, 5, 15, 15], [22, 5, 42, 15], [5, 22, 15, 42], [27, 27, 37, 37]]
    assert list(box(sx.group(*sx.grid([rect(10, 10)] * 4, cols=2, buff=0, at=(0, 0))))) == [-10, -10, 10, 10]


def test_placed_drawings_follow_what_moves_and_animate():
    x = Value(0.0)
    mover = lambda: sx.rect(x(), 0, 10, 10, fill="#000000", stroke=None)  # noqa: E731
    label = sx.next_to(rect(4, 4), mover, "right", buff=1)
    q = Sequence().add(mover, label).play(x.to(50), duration=1, ease="linear")
    items = capture(lambda: q.at(0.5)).items
    assert np.round(items[-1].bbox(), 3)[0] == 36, "beside the mover where it is now"
    q2 = Sequence().play(sx.FadeIn(label), duration=1)
    assert len(capture(lambda: q2.at(1)).items) == 1
