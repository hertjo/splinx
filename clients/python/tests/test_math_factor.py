"""Factorisations: the factors multiply back to A, rotations stay rigid, the plane ends at A."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm


def _play(L, F):
    seq = sx.Sequence()
    seq.add(L, F)
    for s in F.steps():
        seq.play(s, duration=1)
    return seq


@pytest.mark.parametrize("A", [[[2, 1], [1, 2]], [[3, 1], [0, 2]], [[1, 2], [3, 1]], [[2, 0], [0, 2]]])
def test_eigen_decomposition_rebuilds_a(A):
    P = sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))
    L = sm.LinearMap(P)
    E = sm.EigenDecomposition(L, A, 10, 30)
    assert np.allclose(E.P @ E.D @ E.Pinv, A)
    seq = _play(L, E)
    seq._update_values(1.0)
    assert np.allclose(L.matrix(), E.Pinv)
    seq._update_values(seq.duration)
    assert np.allclose(L.matrix(), A)
    assert sx.capture(E).items


def test_eigenvectors_read_well():
    E = sm.EigenDecomposition(sm.LinearMap(sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))), [[2, 1], [1, 2]], 0, 0)
    assert np.allclose(np.abs(E.P), 1), "(1, 1) and (−1, 1), not 0.71s"


def test_no_real_eigenbasis_is_refused():
    L = sm.LinearMap(sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3)))
    with pytest.raises(ValueError):
        sm.EigenDecomposition(L, [[1, 1], [0, 1]], 0, 0)
    with pytest.raises(ValueError):
        sm.EigenDecomposition(L, [[0, -1], [1, 0]], 0, 0)


@pytest.mark.parametrize("A", [[[1, 2], [-0.5, 1.5]], [[2, 1], [1, 3]], [[0, -2], [1, 0]], [[1, 2], [3, 1]]])
def test_svd_rotate_stretch_rotate(A):
    P = sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))
    L = sm.LinearMap(P)
    S = sm.SVD(L, A, 10, 30)
    assert np.allclose(S.U @ S.S @ S.Vt, A)
    assert np.linalg.det(S.Vt) == pytest.approx(1), "V a rotation"
    assert np.all(np.diag(S.S) >= 0)
    seq = _play(L, S)
    for t in np.linspace(0, 1, 9):  # Vᵀ: rigid all the way
        seq._update_values(float(t))
        M = L.matrix()
        assert np.allclose(M.T @ M, np.eye(2), atol=1e-9)
    seq._update_values(seq.duration)
    assert np.allclose(L.matrix(), A)


@pytest.mark.parametrize("A", [[[1, 2], [3, 1]], [[0, 1], [1, 0]], [[-2, 0.5], [0.3, 1]]])
def test_signed_svd_keeps_u_a_rotation_and_never_flattens(A):
    P = sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))
    # the default: Σ ≥ 0, U a reflection whose step passes through a flat plane
    L0 = sm.LinearMap(P)
    S0 = sm.SVD(L0, A, 10, 30)
    assert np.linalg.det(S0.U) == pytest.approx(-1) and np.all(np.diag(S0.S) >= 0) and not S0.signed
    seq0 = _play(L0, S0)
    flat = []
    for t in np.linspace(2, 3, 101):
        seq0._update_values(float(t))
        flat.append(abs(np.linalg.det(L0.matrix())))
    assert min(flat) < 0.05 * abs(np.linalg.det(np.asarray(A, float)))
    # signed: U a rotation, the reflection in Σ's last entry, |det| > 0 all the way, ending at A
    L = sm.LinearMap(P)
    S = sm.SVD(L, A, 10, 30, signed=True)
    assert S.signed and np.allclose(S.U @ S.S @ S.Vt, A)
    assert np.linalg.det(S.U) == pytest.approx(1) and np.linalg.det(S.Vt) == pytest.approx(1)
    assert S.S[0, 0] > 0 > S.S[1, 1]
    seq = _play(L, S)
    dets = []
    for t in np.linspace(0, seq.duration, 301):
        seq._update_values(float(t))
        dets.append(np.linalg.det(L.matrix()))
    assert min(abs(d) for d in dets) > 0.2 * min(1.0, abs(np.linalg.det(A)))
    assert dets[0] > 0 > dets[-1]
    seq._update_values(seq.duration)
    assert np.allclose(L.matrix(), A)
    for t in np.linspace(2, 3, 9):  # U: rigid
        seq._update_values(float(t))
        M = L.matrix() @ np.linalg.inv(S.S @ S.Vt)
        assert np.allclose(M.T @ M, np.eye(2), atol=1e-9)
    seq._update_values(1 + _cut())  # the mirror line is lit around the cut
    assert any(it.look.get("dash") for it in sx.capture(S).items)


def _cut():
    from splinx.math.factor import _StretchThenMirror
    return _StretchThenMirror.CUT - 0.03


def test_signed_svd_changes_nothing_when_det_is_positive():
    P = sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))
    a = sm.SVD(sm.LinearMap(P), [[2, 1], [1, 3]], 10, 30)
    b = sm.SVD(sm.LinearMap(P), [[2, 1], [1, 3]], 10, 30, signed=True)
    assert not b.signed and np.allclose(a.U, b.U) and np.allclose(a.S, b.S)
