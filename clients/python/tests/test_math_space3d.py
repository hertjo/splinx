"""Linear maps of space: 3×3 matrix paths, the camera agreeing with Scene3D, the cube's faces and colours."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm


def _rot(axis, th):
    a = np.asarray(axis, float) / np.linalg.norm(axis)
    K = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(th) * K + (1 - np.cos(th)) * K @ K


def test_three_by_three_paths():
    rng = np.random.default_rng(3)
    for _ in range(6):
        M = rng.normal(size=(3, 3))
        if np.linalg.det(M) < 0:
            M[:, 0] *= -1
        p = sm.MatrixPath(M, "polar")
        assert np.allclose(p(0), np.eye(3)) and np.allclose(p(1), M)
        assert min(np.linalg.det(p(t)) for t in np.linspace(0, 1, 101)) > 0
    R = _rot((1, 2, 2), 2.5)
    q = sm.MatrixPath(R, "polar")
    for t in np.linspace(0, 1, 11):
        assert np.allclose(q(t).T @ q(t), np.eye(3), atol=1e-9), "a rotation turns rigidly"
    assert np.allclose(sm.MatrixPath(-np.eye(3))(1), -np.eye(3))
    F = np.diag([1.0, 1.0, -1.0])
    f = sm.MatrixPath(F, "polar")
    assert np.allclose(f(1), F)


def test_camera_matches_scene3d():
    from splinx.three.scene import Scene3D
    S = sm.LinearSpace3D(0, 0, 400, 300, az=-40, el=30)
    R, U, D = S.frame()
    ref = Scene3D(400, 300, az=-40, el=30)
    assert np.allclose(R, ref.R) and np.allclose(U, ref.U) and np.allclose(D, ref.D)


def test_cube_faces_split_front_and_back_and_take_the_sign_colour():
    t = sm.math_theme()
    for M, col in ((np.eye(3), t.pos), (np.diag([1.0, 1.0, -1.0]), t.neg), ([[1, 0.8, 0], [0, 1, 0], [0, 0, 1]], t.pos)):
        S = sm.LinearSpace3D(0, 0, 400, 300, M)
        faces, d = S._faces(np.asarray(M, float), S.frame())
        assert len(faces) == 6 and sum(f[2] for f in faces) == 3, "three faces towards the camera"
        assert d == pytest.approx(np.linalg.det(M))
        S2 = sm.LinearSpace3D(0, 0, 400, 300, M, lattice=False, basis=False, det=False, axes=False)
        fills = {it.look["fill"] for it in sx.capture(S2).items if it.look.get("fill")}
        assert fills == {col}


def test_timeline_and_budget():
    S = sm.LinearSpace3D(0, 0, 400, 300)
    A = np.array([[1, 1, 0], [0, 1, 0], [0, 0, 1]], float)
    seq = sx.Sequence()
    seq.add(S)
    seq.play(S.to(A), S.turn(az=20, el=10))
    seq.play(S.apply(np.diag([1.0, 1.0, -1.0])))
    seq._update_values(1.0)
    assert np.allclose(S.matrix(), A) and np.allclose(S.camera(), [20, 10])
    seq._update_values(2.0)
    assert np.linalg.det(S.matrix()) == pytest.approx(-1)
    shapes = [it for it in sx.capture(S).items if "glyph" not in it.meta]
    assert len(shapes) <= 30
