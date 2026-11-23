"""splinx.math.ODEParticles: particles that follow the exact solution of a linear ODE, in the plane and in space,
coloured by speed, drawn at a cost that does not grow with their number."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.morph import capture
import splinx.math as sm


def expm(A, t):
    """exp(tA) by scaling and squaring a Taylor series (exact enough for these small matrices)."""
    M = np.asarray(A, float) * t
    k = max(0, int(np.ceil(np.log2(max(np.abs(M).sum(), 1e-16)))) + 4)
    M = M / 2 ** k
    E, term = np.eye(len(M)), np.eye(len(M))
    for j in range(1, 20):
        term = term @ M / j
        E = E + term
    for _ in range(k):
        E = E @ E
    return E


@pytest.mark.parametrize("A", [
    [[-0.3, -1.0], [1.0, -0.3]],          # a stable spiral
    [[0.2, 0.0], [0.0, -0.7]],            # a saddle
    [[-0.5, 1.0], [0.0, -0.5]],           # a degenerate node
])
def test_planar_particles_follow_the_exact_solution(A):
    A = np.array(A)
    P = sx.Plot(0, 0, 200, 200, (-3, 3), (-3, 3))
    f = lambda x, y: (A[0, 0] * x + A[0, 1] * y, A[1, 0] * x + A[1, 1] * y)  # noqa: E731
    fl = sm.ODEParticles(P, f, n=300, seed=3, dt=0.01, duration=6.0)
    x0 = fl.paths[0]
    for t in (0.0, 1.0, 2.5, 6.0):                      # on steps: Runge–Kutta's accuracy
        exact = x0 @ expm(A, t).T
        np.testing.assert_allclose(fl.positions(t), exact, atol=1e-8)
    for t in (0.333, 4.567):                            # between steps: the Hermite cubic, O(dt⁴)
        np.testing.assert_allclose(fl.positions(t), x0 @ expm(A, t).T, atol=1e-8)
    # the speed is |A x| along the way
    k = 250
    np.testing.assert_allclose(fl.speeds(k * 0.01), np.linalg.norm(fl.paths[k] @ A.T, axis=1), rtol=2e-2)


def test_hermite_error_between_steps_is_fourth_order_and_linear_second_order():
    A = np.array([[-0.3, -1.0], [1.0, -0.3]])            # a linear spiral sink
    P = sx.Plot(0, 0, 200, 200, (-2, 2), (-2, 2))
    f = lambda x, y: (A[0, 0] * x + A[0, 1] * y, A[1, 0] * x + A[1, 1] * y)  # noqa: E731
    err = {}
    for interp in ("hermite", "linear"):
        for h in (0.2, 0.1, 0.05):
            fl = sm.ODEParticles(P, f, n=50, seed=2, dt=h, duration=4.0, interp=interp)
            x0 = fl.paths[0]
            mids = (np.arange(int(round(4.0 / h))) + 0.5) * h          # every midpoint between steps
            err[interp, h] = max(np.abs(fl.positions(t) - x0 @ expm(A, t).T).max() for t in mids)
            for k in (0, 7, len(fl.paths) - 1):                    # at the steps: the computed points themselves
                np.testing.assert_array_equal(fl.positions(k * h), fl.paths[k])
    for h in (0.2, 0.1):
        assert 12 < err["hermite", h] / err["hermite", h / 2] < 20, err   # halving h: ÷ 16
        assert 3.5 < err["linear", h] / err["linear", h / 2] < 4.5, err   # halving h: ÷ 4
    assert err["hermite", 0.2] < err["linear", 0.2] / 100
    lin = sm.ODEParticles(P, f, n=50, seed=2, dt=0.1, duration=4.0, interp="linear")
    her = sm.ODEParticles(P, f, n=50, seed=2, dt=0.1, duration=4.0)
    np.testing.assert_array_equal(lin.paths, her.paths)
    np.testing.assert_allclose(her.velocities, her.paths @ A.T)
    with pytest.raises(ValueError, match="interp"):
        sm.ODEParticles(P, f, n=5, interp="spline")


def test_particles_in_space_follow_a_linear_system_and_lorenz_matches_its_trajectories():
    A = np.array([[-0.2, -1.0, 0.0], [1.0, -0.2, 0.0], [0.0, 0.0, -0.5]])
    S = sx.Scene3D(300, 300, box=((-2, 2), (-2, 2), (-2, 2)))
    fl = sm.ODEParticles(S, lambda X: X @ A.T, n=50, seed=1, dt=0.01, duration=3.0)
    assert fl.paths.shape == (301, 50, 3)
    np.testing.assert_allclose(fl.positions(3.0), fl.paths[0] @ expm(A, 3.0).T, atol=1e-8)
    lz = sm.ODEParticles(S, "lorenz", n=20, seed=2, dt=0.005, duration=2.0, r=14.0)
    np.testing.assert_array_equal(lz.paths, sm.trajectories("lorenz", lz.paths[0], dt=0.005, steps=400, r=14.0))
    c = np.array(sm.SYSTEMS["lorenz"][1])
    assert np.linalg.norm(lz.paths[0] - c, axis=1).max() <= 2.0, "random starts in a ball round the typical start"


def test_random_starts_fill_the_window_and_are_seeded():
    P = sx.Plot(0, 0, 200, 100, (-2, 4), (0, 1))
    f = lambda x, y: (0 * x, 0 * y)  # noqa: E731
    a = sm.ODEParticles(P, f, n=500, seed=4, duration=0.1)
    b = sm.ODEParticles(P, f, n=500, seed=4, duration=0.1)
    np.testing.assert_array_equal(a.paths, b.paths)
    x, y = a.paths[0].T
    assert x.min() >= -2 and x.max() <= 4 and y.min() >= 0 and y.max() <= 1 and np.ptp(x) > 5
    with pytest.raises(ValueError, match="starts"):
        sm.ODEParticles(P, f, starts=np.zeros((3, 3)))


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_a_frame_costs_the_same_for_ten_or_two_thousand_particles(engine):
    P = sx.Plot(0, 0, 300, 300, (-3, 3), (-3, 3))
    f = lambda x, y: (-y - 0.1 * x, x - 0.1 * y)  # noqa: E731
    counts = []
    for n in (10, 2000):
        fl = sm.ODEParticles(P, f, n=n, seed=0, duration=4.0, trail=1.0, classes=6, pieces=4)
        fl.time._now = 3.0
        counts.append(len(capture(fl).items))
    assert counts[1] <= 6 * 4 + 6 * 2 + 4 and counts[1] <= counts[0] + 30
    # faster particles (further out on a rotation) get later colours of the ramp
    fl = sm.ODEParticles(P, f, starts=[(0.3, 0.0), (2.5, 0.0)], duration=2.0, color="speed")
    cls, cols = fl._classes(0.5)
    assert cls[1] > cls[0]


def test_particles_outside_the_window_are_not_drawn(engine):
    P = sx.Plot(10, 10, 100, 100, (0, 1), (0, 1))
    fl = sm.ODEParticles(P, lambda x, y: (1 + 0 * x, 0 * y), starts=[(0.5, 0.5), (0.95, 0.5)], duration=1.0,
                         trail=0.2, dot=2.0)
    fl.time._now = 0.3                                  # the second has left on the right
    d = capture(fl)
    x0, y0, x1, y1 = d.bbox()
    assert x1 <= 110 + 2.5 and x0 >= 10
