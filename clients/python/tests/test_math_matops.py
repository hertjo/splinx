"""Products and determinants played out: exact values, the working adding up, the product filling in."""
from fractions import Fraction

import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm
from splinx.math.matops import _det


def _play(obj, steps):
    seq = sx.Sequence()
    seq.add(obj)
    for s in steps:
        seq.play(s, duration=1)
    return seq


def test_matmul_fills_in_the_exact_product():
    A, B = [[1, 2, 0], [3, 4, -1]], [[5, 6], [7, -8], [Fraction(1, 2), 2]]
    AB = sm.MatMul(A, B, 10, 60)
    ref = (np.array(A, float) @ np.array(B, float))
    assert np.allclose(np.array(AB.value, float), ref) and AB.value[1][0] == Fraction(85, 2)
    steps = AB.steps()
    assert len(steps) == 4
    seq = _play(AB, steps)
    seq._update_values(0.0)
    assert np.allclose(AB.C.numeric(), 0)
    seq._update_values(1.0)
    assert AB.C.numeric()[0, 0] == pytest.approx(ref[0, 0]) and AB.C.numeric()[1, 1] == 0
    seq._update_values(seq.duration)
    assert np.allclose(AB.C.numeric(), ref)
    for t in np.linspace(0, seq.duration, 17):
        seq._update_values(float(t))
        assert sx.capture(AB).items
    w0 = AB.C.bbox()
    seq._update_values(0.0)
    assert AB.C.bbox() == pytest.approx(w0), "the product's brackets stay put while it fills in"
    v = sm.MatMul([[1, 2], [3, 4]], [5, 6], 0, 0)
    assert v.value == [[17], [39]]
    with pytest.raises(ValueError):
        sm.MatMul([[1, 2]], [[1, 2]], 0, 0)


@pytest.mark.parametrize("A", [[[3, 1], [2, 4]], [[2, 1, 3], [0, 4, 1], [5, 2, 0]], [[1, 2], [2, 4]],
                               [[0, 1, 2], [1, 0, 3], [4, -3, 8]], [[2, 0, 1, 3], [1, 1, 0, 2], [0, 3, 1, 1], [1, 0, 2, 0]]])
def test_determinant_working_adds_up(A):
    exact = _det([[Fraction(v) for v in r] for r in A])
    assert exact == pytest.approx(np.linalg.det(np.array(A, float)), abs=1e-9)
    methods = ["auto", "cofactor"] + (["cross"] if len(A) == 2 else []) + (["sarrus"] if len(A) == 3 else [])
    for m in methods:
        D = sm.Determinant(A, 20, 60, method=m)
        assert D.value == exact
        if D.method == "cofactor":
            total = sum(sign * a0 * dm for sign, _, (a0, dm) in D.terms)
        else:
            total = sum(sign * prod for sign, _, prod in D.terms)
        assert total == exact, m
        steps = D.steps()
        assert len(steps) == len(D.terms) + 1 + (D.method == "sarrus")
        seq = _play(D, steps)
        for t in np.linspace(0, seq.duration, 13):
            seq._update_values(float(t))
            assert sx.capture(D).items


def test_determinant_rejects_bad_input():
    with pytest.raises(ValueError):
        sm.Determinant([[1, 2, 3], [4, 5, 6]], 0, 0)
    with pytest.raises(ValueError):
        sm.Determinant([[1, 2], [3, 4]], 0, 0, method="sarrus")
    with pytest.raises(ValueError):
        sm.Determinant([[1, 2], [3, 4]], 0, 0, where="left")
