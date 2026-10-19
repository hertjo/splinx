"""Matrices (LaTeX, entries tagged) and tables (measured cells)."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import capture


def test_matrix_entries_are_tagged_and_brackets_checked():
    M = lambda: sx.matrix([[1, 2], [3, 40]], 50, 50, 14)  # noqa: E731
    items = capture(M).items
    tags = {it.meta.get("tag") for it in items} - {None}
    assert tags == {"m0_0", "m0_1", "m1_0", "m1_1"}
    four = sx.entry(M, 1, 1)
    assert len(four.items) == 2, "the glyphs 4 and 0"
    assert sx.entry(M, 0, 0).bbox()[0] < four.bbox()[0]
    with pytest.raises(ValueError, match="brackets"):
        sx.matrix([[1]], 0, 0, brackets="<")


def test_table_cells_lines_and_boxes():
    T = sx.Table([[1, 22], [333, 4]], 10, 20, size=9, col_labels=["$a$", "$b$"], row_labels=["x", "y"], pad=4)
    x0, y0, x1, y1 = T.bbox()
    assert (x0, y0) == (10, 20)
    b00, b01, b10 = T.box(0, 0), T.box(0, 1), T.box(1, 0)
    assert b00[2] == b01[0] and b00[3] == b10[1], "cells touch"
    assert b00[2] - b00[0] == pytest.approx(b10[2] - b10[0]), "one width per column"
    assert b10[1] > y0 and b00[0] > x0, "labels take the first row and column"
    assert len(T.cells()) == 4 + 2 + 2
    one = capture(T.cell(1, 0)).bbox()
    assert b10[0] < one[0] and one[2] < b10[2] and b10[1] < one[1] and one[3] < b10[3], "inside its cell"
    lines, = capture(T.grid).items
    assert len(lines.subs) == 2 + 2, "inner lines between three columns and three rows"
    assert len(capture(T).items) > 4
    boxed = sx.Table([[1]], 0, 0, lines="all")
    assert capture(boxed.grid).items, "a box around a single cell"
    with pytest.raises(ValueError):
        sx.Table([[1]], 0, 0, lines="dotted")
