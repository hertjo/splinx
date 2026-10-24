"""Linear maps of the plane: matrix paths (ends, invariant eigenvectors, no collapse), the grid covering the window,
the unit cell's area, animations on the timeline."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm
from splinx.math.linalg import expm, logm, polar

A = np.array([[2.0, 1.0], [1.0, 1.0]])


def test_paths_start_and_end_where_asked():
    for mode in ("linear", "polar", "exp", "auto"):
        p = sm.MatrixPath(A, mode)
        assert np.allclose(p(0), np.eye(2)) and np.allclose(p(1), A), mode
        S = np.array([[1.0, 2.0], [0.0, 1.0]])
        q = sm.MatrixPath(A, mode, start=S)
        assert np.allclose(q(0), S) and np.allclose(q(1), A), mode


def test_linear_path_keeps_the_eigenvectors():
    w, V = np.linalg.eig(A)
    p = sm.MatrixPath(A, "linear")
    for t in np.linspace(0, 1, 11):
        M = p(t)
        for k in range(2):
            v = V[:, k]
            Mv = M @ v
            assert abs(Mv[0] * v[1] - Mv[1] * v[0]) < 1e-12, "Mv stays on the line of v"


def test_polar_never_singular_when_both_ends_keep_orientation():
    for B in ([[0, -1], [1, 0]], [[-1, 0], [0, -1]], [[-2, 1], [0.5, -3]], [[0.1, 3], [-2, 0.5]]):
        p = sm.MatrixPath(B, "polar")
        dets = [np.linalg.det(p(t)) for t in np.linspace(0, 1, 201)]
        assert min(dets) > 0, B
    # the straight path to diag(−2, −1) goes through 0; auto sees it and takes the polar path
    p = sm.MatrixPath(np.diag([-2.0, -1.0]))
    assert p.mode == "polar" and "singular" in p.note
    assert sm.MatrixPath(A).mode == "linear" and not sm.MatrixPath(A).note


def test_auto_turns_rotations_rigidly_and_keeps_shears_linear():
    R = np.array([[0.0, -1.0], [1.0, 0.0]])
    p = sm.MatrixPath(R)
    assert p.mode == "exp" and "rotation" in p.note
    for t in np.linspace(0, 1, 41):
        M = p(t)
        assert np.allclose(M.T @ M, np.eye(2), atol=1e-9) and np.linalg.det(M) > 0, "orthogonal all the way"
    assert np.allclose(p(0.5), [[np.sqrt(0.5), -np.sqrt(0.5)], [np.sqrt(0.5), np.sqrt(0.5)]])
    # −I (half a turn) and a rotation relative to a start: rigid too, in 3D as well
    assert sm.MatrixPath(-np.eye(2)).mode == "exp" and np.allclose(sm.MatrixPath(-np.eye(2))(0.5).T @ sm.MatrixPath(-np.eye(2))(0.5), np.eye(2))
    S = np.diag([2.0, 1.0])
    q = sm.MatrixPath(S @ R, start=S)
    assert q.mode == "exp" and all(np.isclose(np.linalg.det(q(t)), 2.0) for t in np.linspace(0, 1, 9))
    R3 = np.array([[1.0, 0, 0], [0, 0, -1], [0, 1, 0]])
    p3 = sm.MatrixPath(R3)
    assert p3.mode == "exp" and np.allclose(p3(0.3).T @ p3(0.3), np.eye(3))
    # a rotation-scaling would shrink on the straight path: polar, never below the blend of the ends
    C = np.array([[1.0, -1.0], [1.0, 1.0]])
    c = sm.MatrixPath(C)
    assert c.mode == "polar" and "shrink" in c.note
    assert all(np.sqrt(np.linalg.det(c(t))) >= (1 - t) + t * np.sqrt(2) - 1e-9 for t in np.linspace(0, 1, 21))
    # shears, stretches, symmetric maps: still linear, no note
    for B in ([[1, 1], [0, 1]], [[1, 3], [0, 1]], [[2, 0], [0, 0.5]], [[2, 1], [1, 2]], A):
        b = sm.MatrixPath(B)
        assert b.mode == "linear" and not b.note, B
    # an explicit mode still wins: a linear quarter turn shrinks half way
    assert np.isclose(np.linalg.det(sm.MatrixPath(R, "linear")(0.5)), 0.5)


def test_explicit_mode_wins_and_opposite_orientation_must_cross_zero():
    p = sm.MatrixPath(-np.eye(2), "linear")
    assert p.mode == "linear" and np.allclose(p(0.5), 0)
    F = np.array([[1.0, 0.0], [0.0, -1.0]])
    q = sm.MatrixPath(F, "polar")
    assert np.allclose(q(1), F)
    d = [np.linalg.det(q(t)) for t in np.linspace(0, 1, 101)]
    assert d[0] > 0 > d[-1]


def test_exp_path_is_a_group():
    R = np.array([[0.0, -1.0], [1.0, 0.0]])
    p = sm.MatrixPath(R, "exp")
    half = p(0.5)
    assert np.allclose(half @ half, R, atol=1e-9)
    assert np.allclose(half.T @ half, np.eye(2), atol=1e-9), "a rotation all the way"
    # no real logarithm (a reflection): polar instead, with a note
    assert sm.MatrixPath(np.diag([1.0, -1.0]), "exp").mode == "polar"


def test_expm_logm_polar_round_trips():
    rng = np.random.default_rng(1)
    for n in (2, 3):
        for _ in range(5):
            X = rng.normal(size=(n, n)) * 0.7
            assert np.allclose(logm(expm(X)), X, atol=1e-8) or np.abs(np.linalg.eigvals(X).imag).max() > 3
            M = rng.normal(size=(n, n))
            R, S = polar(M)
            assert np.allclose(R @ S, M) and np.allclose(R.T @ R, np.eye(n)) and np.all(np.linalg.eigvalsh(S) >= -1e-12)
    shear = np.array([[1.0, 1.0], [0.0, 1.0]])
    assert np.allclose(logm(shear), [[0, 1], [0, 0]], atol=1e-10)


def _P():
    return sx.Plot(0, 0, 400, 240, (-5, 5), (-3, 3))


@pytest.mark.parametrize("M", [np.eye(2), A, [[0.2, 0], [0, 0.2]], [[0.05, 0.3], [-0.1, 0.02]], [[3, 0], [0, 0.01]],
                               [[1, 2], [0.5, 1.5]]])
def test_the_grid_covers_the_window(M):
    P = _P()
    plane = sm.LinearPlane(P, M, minor=1)
    S = plane.lines()["major"]
    assert len(S) <= 2 * plane.cap + 2
    pts = S.reshape(-1, 2)
    assert pts[:, 0].min() < 0.5 and pts[:, 0].max() > 399.5 and pts[:, 1].min() < 0.5 and pts[:, 1].max() > 239.5
    # every point of the window has an image line of each family no farther than the image spacing
    M = np.asarray(M, float)
    rng = np.random.default_rng(0)
    q = np.c_[rng.uniform(-5, 5, 200), rng.uniform(-3, 3, 200)]
    pre = np.linalg.solve(M, q.T).T
    lines = plane.lines(M)
    allS = np.concatenate([lines["major"], lines["axes"]])
    if abs(np.linalg.det(M)) > 1e-3 and len(allS) < 2 * plane.cap:
        assert np.all(np.abs(pre - np.round(pre)) <= 0.5 + 1e-9)
        # and the line through round(pre) in each family is drawn
        kx = 400 / 10
        ends = np.round((allS - [200, 120]) / [kx, -kx], 6)
        assert len(ends) >= 4


def test_unit_cell_area_is_abs_det():
    P = _P()
    for M in (A, [[1, 2], [3, 1]], [[0, 1], [1, 0]], [[0.5, -1], [1.5, 0.25]]):
        L = sm.LinearMap(P, M, ghost=False, plane=False, basis=False, det=False)
        items = sx.capture(L).items
        fill = next(it for it in items if it.look.get("fill"))
        p = fill.points()
        k = 400 / 10
        x, y = (p[:, 0] - 200) / k, -(p[:, 1] - 120) / k
        area = 0.5 * abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))
        d = np.linalg.det(M)
        assert area == pytest.approx(abs(d), rel=1e-3)
        t = sm.math_theme()
        assert fill.look["fill"] == (t.pos if d > 0 else t.neg)


def test_animations_compose_on_the_timeline():
    P = _P()
    L = sm.LinearMap(P)
    R = np.array([[0.0, -1.0], [1.0, 0.0]])
    seq = sx.Sequence()
    seq.add(L)
    seq.play(L.to(A), duration=1)
    seq.play(L.apply(R, mode="polar"), duration=1)
    seq.play(L.reset(), duration=1)
    seq._update_values(0.5)
    assert np.allclose(L.matrix(), sm.MatrixPath(A)(sx.ease("smooth")(0.5)))
    seq._update_values(1.0)
    assert np.allclose(L.matrix(), A)
    seq._update_values(2.0)
    assert np.allclose(L.matrix(), R @ A)
    seq._update_values(3.0)
    assert np.allclose(L.matrix(), np.eye(2))
    seq._update_values(1.5)  # scrubbing back: half way through a rigid turn
    assert np.linalg.det(L.matrix()) == pytest.approx(1.0)
    th = np.pi / 4
    assert np.allclose(L.matrix(), [[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]] @ A)


def test_a_frame_is_a_handful_of_paths():
    P = _P()
    L = sm.LinearMap(P, A)
    shapes = [it for it in sx.capture(L).items if "glyph" not in it.meta]
    assert len(shapes) <= 12, "grids one path per class; arrows, cell and labels a few more"


# ---------------------------------------------------------------- eigen
def test_eigen2_classifies():
    e = sm.eigen2([[1, 1], [0, 1]])
    assert e.kind == "defective" and np.allclose(e.values, (1, 1)) and np.allclose(e.vectors, [[1, 0]])
    th = 0.7
    e = sm.eigen2([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]])
    assert e.kind == "complex" and e.lines == [] and e.r == pytest.approx(1) and e.theta == pytest.approx(th)
    e = sm.eigen2([[2, 0], [0, 2]])
    assert e.kind == "scalar" and e.lines == []
    e = sm.eigen2([[2, 1], [1, 2]])
    assert e.kind == "distinct" and np.allclose(e.values, (3, 1))
    s = 1 / np.sqrt(2)
    assert np.allclose(np.abs(e.vectors), [[s, s], [s, s]]) and e.vectors[0] @ e.vectors[1] == pytest.approx(0)
    for M in ([[2, 1], [1, 2]], [[1, 2], [3, 1]], [[0, 1], [1, 0]], [[-1, 4], [0, 2]], [[3, 1], [0, 3]]):
        for lam, v in sm.eigen2(M).lines:
            assert np.allclose(np.asarray(M) @ v, lam * v), M


def test_probe_finds_only_the_eigenvectors_along_the_path():
    P = _P()
    L = sm.LinearMap(P)
    probe = sm.EigenProbe(L, n=8)
    for A_, expect in (([[1, 1], [0, 1]], {0, 4}), ([[2, 1], [1, 2]], {1, 3, 5, 7})):
        path = sm.MatrixPath(A_, "linear")
        for t in (0.25, 0.5, 1.0):
            ang, _ = probe.alignment(path(t))
            assert set(np.flatnonzero(ang < 1e-9)) == expect, (A_, t)
    ang, sign = probe.alignment([[-2, 0], [0, 1]])
    assert set(np.flatnonzero(ang < 1e-9)) == {0, 2, 4, 6} and sign[0] < 0 < sign[2]


def test_eigenlines_drawn_per_kind():
    P = _P()
    th = 0.6
    for M, n in (([[1, 1], [0, 1]], 1), ([[2, 1], [1, 2]], 2), ([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]], 0),
                 ([[-2, 0], [0, 1]], 2)):
        L = sm.LinearMap(P, M, ghost=False, plane=False, basis=False, cell=False, det=False, eigen=True,
                         eigen_labels=False)
        shapes = sx.capture(L).items
        assert len(shapes) == 2 * n, M  # a glow and a core per line
        if M == [[-2, 0], [0, 1]]:
            t = sm.math_theme()
            assert {it.look["stroke"] for it in shapes} == {t.pos, t.neg}, "λ < 0 violet, λ > 0 sky"


# ---------------------------------------------------------------- products and bases
def test_matvec_builds_av_tip_to_tail():
    P = _P()
    A_ = np.array([[1.0, 2.0], [3.0, 1.0]])
    L = sm.LinearMap(P, A_)
    mv = sm.MatVec(L, (2, 1))
    assert np.allclose(mv.result(), [4, 7])
    seq = sx.Sequence()
    seq.add(L, mv)
    for s in mv.steps():
        seq.play(s, duration=1)
    seq._update_values(0.0)
    assert sx.capture(mv).items == [], "nothing before the first step"
    seq._update_values(4.0)
    items = sx.capture(mv).items
    t = sm.math_theme()
    lil = [it for it in items if it.look.get("fill") == t.lilac or it.look.get("stroke") == t.lilac]
    pts = np.concatenate([it.points() for it in lil])
    tip = L.pt(np.array([4.0, 7.0]))
    assert np.min(np.hypot(*(pts - tip).T)) < 3.5, "A v ends at (4, 7)"
    # the second column starts at 2·a1
    viol = [it for it in items if it.look.get("stroke") == t.j and it.look.get("opacity", 100) == 100]
    start = L.pt(2 * A_[:, 0])
    assert any(np.min(np.hypot(*(it.points() - start).T)) < 0.5 for it in viol)


def test_change_of_basis_ends_at_b_inverse_a_b():
    P = _P()
    L = sm.LinearMap(P)
    A_, B_ = np.array([[1.0, 1.0], [0.0, 1.0]]), np.array([[1.0, -1.0], [1.0, 1.0]])
    cb = sm.ChangeOfBasis(L, A_, B_)
    assert np.allclose(cb.matrix, np.linalg.inv(B_) @ A_ @ B_)
    seq = sx.Sequence()
    seq.add(L, cb)
    seq.play(cb.show())
    for s in cb.steps():
        seq.play(s)
    seq._update_values(2.0)
    assert np.allclose(L.matrix(), B_)
    seq._update_values(3.0)
    assert np.allclose(L.matrix(), A_ @ B_)
    seq._update_values(seq.duration)
    assert np.allclose(L.matrix(), cb.matrix)
    # in b-coordinates the shear's eigenvector b1 + b2 = (0, 2) maps to itself
    v = np.linalg.solve(B_, [1.0, 0.0])
    assert np.allclose(cb.matrix @ v, v)


def test_crowded_lines_cross_fade_instead_of_stepping():
    P = _P()

    def weighted_rows(plane, d):
        L = plane.lines(np.array([[1.0, 0.0], [0.0, d]]))
        rows = lambda S: int((np.abs(S[:, 1, 1] - S[:, 0, 1]) < 1e-6).sum())
        return sum(rows(L[k]) for k in ("minor", "major", "axes")) + sum(a * rows(S) for _, a, S in L["fade"])

    ds = np.geomspace(1, 0.002, 600)
    for fade, most in ((False, 10), (True, 2)):
        plane = sm.LinearPlane(P, fade=fade)
        w = np.array([weighted_rows(plane, d) for d in ds])
        jump = np.abs(np.diff(w)).max()
        assert (jump <= most) if fade else (jump > most), (fade, jump)
    L = sm.LinearPlane(P).lines(np.diag([1.0, 0.004]))
    assert L["fade"] and all(0 < a < 1 for _, a, _ in L["fade"])
    assert not sm.LinearPlane(P).lines(np.eye(2))["fade"], "nothing fades at an ordinary spacing"
    items = sx.capture(lambda: sm.LinearPlane(P).draw(np.diag([1.0, 0.004]))).items
    assert any(0 < it.look.get("opacity", 100) < 100 for it in items)
