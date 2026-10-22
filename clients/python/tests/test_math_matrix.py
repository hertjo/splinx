"""Animated matrices: exact entries, number typesetting, layout that never overlaps, ticking values on the timeline,
highlights, and a linear map following the matrix."""
from fractions import Fraction

import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm
from splinx.math._typeset import expr_art, number_art, number_spec


def test_entries_are_exact_and_latex_passes_through():
    M = sm.Matrix([[1, 0.5, -2], ["x", np.pi, None]])
    v = M.values()
    assert v[0] == [Fraction(1), Fraction(1, 2), Fraction(-2)]
    assert v[1][0] == "x" and isinstance(v[1][1], float) and v[1][2] is None
    assert M.shape == (2, 3) and M[0, 1] == Fraction(1, 2)
    assert np.allclose(sm.Matrix(np.arange(4).reshape(2, 2)).array(), [[0, 1], [2, 3]])
    with pytest.raises(ValueError):
        sm.Matrix([[1, 2], [3]])
    with pytest.raises(ValueError):
        sm.Matrix([[1]], brackets="<")


def test_number_specs_and_fraction_art():
    assert number_spec(3) == ("plain", "3")
    assert number_spec(Fraction(-3, 4)) == ("frac", True, "3", "4")
    assert number_spec(0.25) == ("frac", False, "1", "4")
    assert number_spec(np.sqrt(2)) == ("plain", "1.41")
    assert number_spec(1.999, 2) == ("plain", "2")
    assert number_spec(-0.001, 2) == ("plain", "0")
    a = number_art(("frac", True, "3", "4"))
    assert a.asc > 6 and a.desc > 2, "stacked: above and below the baseline"
    assert len(a.glyphs) == 4, "minus, 3, 4 and the rule"
    e = expr_art([2, "*", -3, "+", Fraction(1, 2), "=", Fraction(-11, 2)])
    assert e.w > number_art(("plain", "2")).w * 5


def _cells(M):
    """Boxes of each entry's glyphs as drawn now (by entry)."""
    items = sx.capture(M).items
    by = {}
    for it in items:
        tag = it.meta.get("tag")
        if tag:
            x0, y0, x1, y1 = it.bbox()
            b = by.get(tag)
            by[tag] = (x0, y0, x1, y1) if b is None else (min(b[0], x0), min(b[1], y0), max(b[2], x1), max(b[3], y1))
    return by


def _overlaps(boxes):
    bs = list(boxes.values())
    for i in range(len(bs)):
        for j in range(i + 1, len(bs)):
            a, b = bs[i], bs[j]
            if a[0] < b[2] - 0.2 and b[0] < a[2] - 0.2 and a[1] < b[3] - 0.2 and b[1] < a[3] - 0.2:
                return True
    return False


def test_ticking_numbers_never_overlap_and_stay_inside_the_brackets():
    M = sm.Matrix([[1, 0], [0, 1]], 50, 80, size=16)
    seq = sx.Sequence()
    seq.add(M)
    seq.play(M.to([[2, -1], [Fraction(1, 3), 12]]), duration=1)
    for t in np.linspace(0, 1, 21):
        seq._update_values(float(t))
        boxes = _cells(M)
        assert len(boxes) == 4 and not _overlaps(boxes), t
        x0, y0, x1, y1 = M.bbox()
        for b in boxes.values():
            assert x0 < b[0] and b[2] < x1 and y0 < b[1] and b[3] < y1, t


def test_numeric_follows_the_timeline():
    M = sm.Matrix([[1, 0], [0, 1]])
    seq = sx.Sequence()
    seq.add(M)
    seq.play(M.to([[3, 1], [1, 2]]), duration=1, ease="linear")
    seq.play(M.set(0, 1, 5), duration=1, ease="linear")
    seq._update_values(0.5)
    assert np.allclose(M.numeric(), [[2, 0.5], [0.5, 1.5]], atol=1e-9)
    seq._update_values(1.0)
    assert np.allclose(M.numeric(), [[3, 1], [1, 2]])
    seq._update_values(2.0)
    assert np.allclose(M.numeric(), [[3, 5], [1, 2]])
    assert M.values()[0][1] == 5


def test_highlights_and_the_plane_following_the_matrix():
    P = sx.Plot(0, 0, 300, 200, (-3, 3), (-2, 2))
    M = sm.Matrix([[1, 0], [0, 1]])
    L = sm.LinearMap(P, M)
    seq = sx.Sequence()
    seq.add(L, M)
    seq.play(M.to([[2, 1], [1, 1]]))
    seq.play(M.highlight_column(1))
    seq._update_values(1.0)
    assert np.allclose(L.matrix(), [[2, 1], [1, 1]]) and M.column_level(1) == 0
    seq._update_values(2.0)
    assert M.column_level(1) == pytest.approx(1) and M.column_level(0) == 0
    with pytest.raises(TypeError):
        L.to(np.eye(2))
    t = sm.math_theme()
    glow = [it for it in sx.capture(L).items if it.look.get("stroke") == t.j and it.look.get("opacity", 100) < 100]
    assert glow, "the highlighted column glows its basis vector"
    rects = [it for it in sx.capture(M).items if it.look.get("fill") == t.sky]
    assert len(rects) == 1


def test_morph_and_brackets_draw():
    for b in ("[", "(", "|", "||", ""):
        M = sm.Matrix([[1, 2], [3, 4]], 10, 40, brackets=b)
        seq = sx.Sequence()
        seq.add(M)
        seq.play(M.morph([[4, 3], [2, 1]]))
        seq._update_values(0.5)
        assert sx.capture(M).items
        seq._update_values(1.0)
        assert M.values() == [[4, 3], [2, 1]]
