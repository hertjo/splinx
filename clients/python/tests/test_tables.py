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


def test_table_highlights_rows_columns_labels_and_plain_fonts():
    T = sx.Table([[1, 22], [333, 4]], 10, 20, size=9, col_labels=["$a$", "$b$"], row_labels=["x", "y"], pad=4)
    hi, = capture(T.highlight(1, 0, color="#1EAAF3", opacity=30, pad=0)).items
    assert np.allclose(hi.bbox(), T.box(1, 0), atol=0.01) and hi.look["opacity"] == 30
    row, col = T.row_box(0), T.column_box(1)
    assert row[0] == T.bbox()[0] and row[2] == T.bbox()[2] and row[1] == T.box(0, 0)[1]
    assert col[1] == T.bbox()[1] and col[3] == T.bbox()[3] and col[0] == T.box(0, 1)[0]
    assert T.box(-1, 0)[3] == T.box(0, 0)[1], "-1: the label row, just above"
    assert len(capture(T.row(1)).items) == len(capture(T.cell(1, -1)).items) + len(capture(T.cell(1, 0)).items) \
        + len(capture(T.cell(1, 1)).items)
    box, = capture(T.outline(0, 1, pad=0)).items
    assert box.look["fill"] is None and box.look["stroke"] == "#1EAAF3"
    assert capture(T.highlight_column(0)).items and capture(T.column(-1)).items
    with pytest.raises(IndexError):
        T.box(2, 0)


def test_table_in_a_plain_font(tmp_path):
    from splinx import Session
    sx.use(Session())
    try:
        T = sx.Table([["alpha", "beta"], ["γ", "delta"]], 0, 0, size=10, font="Inter", col_labels=["one", "two"])
        d = capture(T.cell(0, 0)).items
        assert d and all("glyph" in it.meta and it.meta["glyph"].startswith("font:") for it in d)
        x0, y0, x1, y1 = capture(T.cell(0, 0)).bbox()
        b = T.box(0, 0)
        assert b[0] < x0 and x1 < b[2] and b[1] < y0 and y1 < b[3], "inside its cell"
    finally:
        sx.session().close()
        sx._S = None


def test_braces_between_points_with_labels_and_tips():
    B = sx.BraceBetweenPoints((0, 0), (100, 0), label="$x$")
    tip = B.tip()
    assert tip[0] == pytest.approx(50) and tip[1] > 0, "left to right: it points down"
    up = sx.BraceBetweenPoints((0, 0), (100, 0), direction=(0, -1))
    assert up.tip()[1] < 0
    slant = sx.BraceBetweenPoints((0, 0), (60, 80), text="slope")
    bx = capture(slant.brace).bbox()
    assert bx[0] < 0 and bx[2] < 60 and bx[3] > 75, "along the slant, on its right-hand side (down-left)"
    lab = capture(B.label).bbox()
    assert lab[1] > tip[1], "the label beyond the tip"
    shape, = capture(B.brace).items
    assert shape.look["fill"] and not shape.look["stroke"], "a filled, tapered brace"
    line, = capture(sx.Brace((0, 0, 50, 10), style="line")).items
    assert line.look["stroke"] and not line.look["fill"]
    swapped = B.with_label("$y$")
    assert swapped.label_tex == "$y$" and B.label_tex == "$x$"
    moving = [0.0]
    follow = sx.Brace(lambda: sx.rect(moving[0], 0, 40, 10), "bottom")
    a = follow.tip()
    moving[0] = 30
    assert follow.tip()[0] == pytest.approx(a[0] + 30), "measured when drawn: it follows its target"


def test_brace_parts_are_the_same_functions_each_time():
    B = sx.Brace((0, 0, 50, 10), label="$x$")
    assert B.brace is B.brace and B.label is B.label
    C = B.with_label("$y$")
    assert C.label is not B.label and C.label is C.label and capture(C.label).items
