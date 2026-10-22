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


# ---------------------------------------------------------------- row operations, exactly
def _ref_rref(A):
    A = [[Fraction(x) for x in r] for r in A]
    n, m = len(A), len(A[0])
    r = 0
    for c in range(m):
        p = next((i for i in range(r, n) if A[i][c] != 0), None)
        if p is None:
            continue
        A[r], A[p] = A[p], A[r]
        A[r] = [x / A[r][c] for x in A[r]]
        for i in range(n):
            if i != r and A[i][c] != 0:
                A[i] = [x - A[i][c] * y for x, y in zip(A[i], A[r])]
        r += 1
        if r == n:
            break
    return A


def _play_all(M, steps):
    seq = sx.Sequence()
    seq.add(M)
    for s in steps:
        seq.play(s, duration=1)
    return seq


def test_row_operations_are_exact():
    M = sm.Matrix([[2, 1], [4, 3]])
    M.swap_rows(0, 1)
    assert M.values() == [[4, 3], [2, 1]]
    M.scale_row(0, Fraction(1, 4))
    assert M.values()[0] == [1, Fraction(3, 4)] and all(isinstance(v, Fraction) for v in M.values()[0])
    M.add_row(1, 0, -2)
    assert M.values()[1] == [0, Fraction(-1, 2)]
    with pytest.raises(ValueError):
        M.scale_row(0, 0)
    with pytest.raises(ValueError):
        sm.Matrix([["x", 1]]).scale_row(0, 2)


@pytest.mark.parametrize("A", [[[2, 1, 1], [4, 3, 3], [8, 7, 9]], [[0, 2, 1], [1, 1, 0], [3, 0, 1]],
                               [[1, 2, 3], [2, 4, 6], [1, 0, 1]], [[3, 6, 9, 3], [1, 2, 4, 2], [2, 4, 6, 1]],
                               [[0, 0], [0, 5]]])
def test_rref_matches_exact_elimination(A):
    M = sm.Matrix(A)
    steps = M.rref()
    assert M.values() == _ref_rref(A)
    seq = _play_all(M, steps)
    seq._update_values(seq.duration)
    assert np.allclose(M.numeric(), np.array(_ref_rref(A), float))
    G = sm.Matrix(A)
    G.rref(group=True)
    assert G.values() == _ref_rref(A)


@pytest.mark.parametrize("A", [[[2, 1, 1], [4, 3, 3], [8, 7, 9]], [[0, 1], [1, 0]], [[4, 7], [2, 6]],
                               [[1, 2, 0], [0, 1, 3], [2, 0, 1]]])
def test_inverse_by_gauss_jordan_is_exact(A):
    M = sm.Matrix(A)
    steps = M.inverse()
    inv = M.values()
    n = len(A)
    prod = [[sum(Fraction(A[i][k]) * inv[k][j] for k in range(n)) for j in range(n)] for i in range(n)]
    assert prod == [[Fraction(int(i == j)) for j in range(n)] for i in range(n)]
    assert all(isinstance(v, Fraction) for r in inv for v in r)
    seq = _play_all(M, steps)
    seq._update_values(1.0)
    assert M.numeric().shape == (n, 2 * n), "[A | I] after the first step"
    seq._update_values(seq.duration)
    assert np.allclose(M.numeric(), np.linalg.inv(np.array(A, float)))
    with pytest.raises(ValueError):
        sm.Matrix([[1, 2], [2, 4]]).inverse()


def test_add_operation_never_overlaps_entries():
    M = sm.Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 10]], 40, 100, size=14)
    seq = _play_all(M, [M.add_row(1, 0, -4), M.add_row(2, 0, -7)])
    for t in np.linspace(0, 2, 23):
        seq._update_values(float(t))
        boxes = _cells(M)
        assert not _overlaps(boxes), t


def test_transpose_and_shape_changes():
    M = sm.Matrix([[1, 2, 3], [4, 5, 6]], 20, 60)
    seq = _play_all(M, [M.transpose()])
    seq._update_values(0.0)
    before = _cells(M)
    seq._update_values(1.0)
    after = _cells(M)
    assert M.values() == [[1, 4], [2, 5], [3, 6]]
    assert set(before) == set(after), "the same entries, moved"
    two_before = [k for k, b in before.items()][1]  # entry (0, 1), the 2
    assert after[two_before][1] > before[two_before][1], "the 2 moves down to (1, 0)"
    N = sm.Matrix([[1, 2], [3, 4]])
    N.append_row([5, 6])
    N.append_column([7, 8, 9])
    assert N.values() == [[1, 2, 7], [3, 4, 8], [5, 6, 9]]
    N.remove_row(0)
    N.remove_column(1)
    assert N.values() == [[3, 8], [5, 9]]
    N.augment([[1, 0], [0, 1]])
    assert N.state.aug == 2 and N.shape == (2, 4)
    N.take_columns(2, 4)
    assert N.values() == [[1, 0], [0, 1]] and N.state.aug is None


def test_labels_placement_and_the_leading_block():
    with pytest.raises(ValueError):
        sm.Matrix([[1]], labels="left")
    M = sm.Matrix([[2, 1], [1, 1]], 50, 60, labels="below")
    seq = sx.Sequence()
    seq.add(M)
    seq.play(M.scale_row(0, Fraction(1, 2)))
    seq._update_values(0.5)
    x0, y0, x1, y1 = M.bbox()
    below = [it for it in sx.capture(M).items if it.bbox()[1] > y1]
    assert below, "the operation is written under the matrix"
    # an augmented matrix drives the plane with its leading block
    P = sx.Plot(0, 0, 300, 200, (-3, 3), (-2, 2))
    N = sm.Matrix([[2, 1, 1, 0], [1, 1, 0, 1]])
    L = sm.LinearMap(P, N)
    assert np.allclose(L.matrix(), [[2, 1], [1, 1]])
    S = sm.LinearSpace3D(0, 0, 300, 200, N)
    assert np.allclose(S.matrix(), [[2, 1, 1], [1, 1, 0], [0, 0, 1]])


def test_to_along_a_matrix_path_turns_and_shows_what_the_map_shows():
    P = sx.Plot(0, 0, 300, 200, (-3, 3), (-2, 2))
    M = sm.Matrix([[1, 0], [0, 1]], 40, 60, size=16)
    L = sm.LinearMap(P, M)
    seq = sx.Sequence()
    seq.add(L, M)
    seq.play(M.to([[0, -1], [1, 0]], path="polar"), duration=1, ease="linear")
    seq.play(M.to([[0, 1], [1, 0]], path="polar"), duration=1, ease="linear")  # det +1 → −1
    seq.play(M.to([[2, 0], [0, 2]]), duration=1, ease="linear")                # the default: entry by entry
    shown = []
    M._change = (lambda f: lambda *a, **k: (shown.append(k.get("now")), f(*a, **k)))(M._change)
    for t in np.linspace(0, 1, 11)[1:-1]:
        seq._update_values(float(t))
        A = L.matrix()
        assert np.allclose(A.T @ A, np.eye(2), atol=1e-9), "a rigid quarter turn, not a shrinking blend"
        shown.clear()
        sx.capture(M)
        assert sorted(v for v in shown if v is not None) == pytest.approx(sorted(A.ravel())), t
    for t in np.linspace(1, 2, 21)[1:-1]:
        seq._update_values(float(t))
        s = np.linalg.svd(L.matrix(), compute_uv=False)
        assert s[0] == pytest.approx(1, abs=1e-9), "the flip folds across one line: the other direction keeps its length"
    seq._update_values(1.5)
    assert abs(np.linalg.det(L.matrix())) < 1e-9  # orientation must change somewhere
    seq._update_values(2.0)
    assert np.allclose(L.matrix(), [[0, 1], [1, 0]])
    seq._update_values(2.5)
    assert np.allclose(M.numeric(), [[1, 0.5], [0.5, 1]]), "default: entries blend"
    for t in np.linspace(0, 3, 31):
        seq._update_values(float(t))
        boxes = _cells(M)
        assert len(boxes) == 4 and not _overlaps(boxes), t
    with pytest.raises(ValueError):
        M.to([[1, 2, 3], [4, 5, 6]], path="polar")
    with pytest.raises(ValueError):
        M.to([[1, 0], [0, 1]], style="pop", path="polar")
