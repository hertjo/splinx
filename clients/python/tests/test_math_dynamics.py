"""splinx.math.dynamics: escape-time fractals, the logistic map, strange attractors and iterated function systems."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
import splinx.math as sm


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_escape_counts_match_known_points():
    c = np.array([0, -1, 0.25, -0.75 + 0.1j, 1, 2j, 0.5 + 0.5j])
    nu = sm.escape_time(0j, c, 500, interior_check=True)
    assert np.isnan(nu[:3]).all(), "0, −1 and the cusp 1/4 stay bounded"
    assert np.isfinite(nu[3:]).all() and nu[4] < 4 and nu[5] < 4, nu
    assert nu[3] > 20, "near the neck between the cardioid and the bulb escapes slowly"
    # the interior shortcut changes nothing but the time
    np.testing.assert_allclose(np.nan_to_num(sm.escape_time(0j, c, 500)), np.nan_to_num(nu))


def test_fractal_images_have_the_set_dark_and_the_edge_bright():
    P = sx.Plot(0, 0, 160, 90, *sm.complex_window(-0.6, 3.2, 16 / 9))
    rgb = sm.fractal_rgb(P, res=1.0)
    assert rgb.shape == (90, 160, 3) and rgb.dtype == np.uint8
    bg = np.array([8, 7, 42])
    assert (np.abs(rgb[45, 70].astype(int) - bg) < 3).all(), "the main cardioid is the background colour"
    assert rgb.astype(int).sum(-1).max() > 400, "the edge glows"
    J = sm.fractal_rgb(P, "julia", c=-0.8 + 0.156j, res=1.0)
    assert not np.array_equal(J, rgb)
    for coloring in ("bands", "density"):
        assert sm.fractal_rgb(P, coloring=coloring, res=0.5).shape == (45, 80, 3)
    with pytest.raises(ValueError):
        sm.fractal_rgb(P, kind="newton")


def test_zoom_is_exponential_and_windows_keep_the_aspect():
    assert sm.zoom_width(4, 4e-6, 0.5) == pytest.approx(4e-3)
    (x0, x1), (y0, y1) = sm.complex_window(1 + 2j, 3.2, 16 / 9)
    assert (x1 - x0) / (y1 - y0) == pytest.approx(16 / 9) and (x0 + x1) / 2 == pytest.approx(1)


def test_the_bifurcation_diagram_shows_the_period_doubling():
    P = sx.Plot(0, 0, 200, 100, (2.8, 4.0), (0, 1))
    rgb = sm.bifurcation_rgb(P, res=1.0)
    col = rgb[:, int((3.2 - 2.8) / 1.2 * 200)].astype(int).sum(-1)
    lit = np.flatnonzero(col > col.min() + 60)
    groups = np.split(lit, np.flatnonzero(np.diff(lit) > 2) + 1)
    assert len(groups) == 2, f"r = 3.2: a 2-cycle ({[g.tolist() for g in groups]})"
    x = sm.Cobweb(P, sm.logistic(2.8), 0.2, steps=200).orbit
    assert x[-1] == pytest.approx(1 - 1 / 2.8, abs=1e-6), "r = 2.8: settles on the fixed point 1 − 1/r"
    path = sm.Cobweb(P, sm.logistic(3.5), 0.2, steps=10).path(2.5)
    assert len(path) == 6 and path[-1][0] == pytest.approx(path[-2][0]), "half a step: the vertical leg only"


def test_attractors_stay_bounded_and_nearby_starts_part():
    starts = np.array([[0.1, 0.0, 20.0], [0.1001, 0.0, 20.0]])
    path = sm.trajectories("lorenz", starts, dt=0.005, steps=8000)
    assert path.shape == (8001, 2, 3) and np.isfinite(path).all()
    assert np.abs(path[..., :2]).max() < 30 and path[..., 2].max() < 60
    gap = np.linalg.norm(path[:, 0] - path[:, 1], axis=1)
    assert gap[100] < 0.01 and gap[-2000:].max() > 5, "sensitive dependence on initial conditions"
    for name in sm.SYSTEMS:
        assert np.isfinite(sm.trajectories(name, steps=500)).all(), name
    with pytest.raises(ValueError):
        sm.trajectories("lorentz")


def test_ifs_points_lie_in_the_attractor():
    fern = sm.ifs("fern", 20000)
    assert fern.shape == (20000, 2)
    assert fern[:, 0].min() > -3 and fern[:, 0].max() < 3 and fern[:, 1].min() > -0.1 and fern[:, 1].max() < 10.1
    tri = sm.ifs("sierpinski", 5000)
    assert (tri >= -1e-9).all() and (tri <= 1 + 1e-9).all()


def test_the_pieces_draw_in_a_figure():
    def fig():
        P = sx.Plot(0, 0, 160, 90, *sm.complex_window(-0.6, 3.2, 16 / 9))
        sm.fractal(P)
        B = sx.Plot(0, 0, 160, 90, (2.8, 4.0), (0, 1))
        sm.bifurcation(B, res=0.5)
        sm.Cobweb(B, sm.logistic(3.7), 0.2, steps=20).draw(upto=7.5)
        S = sx.Scene3D(160, 90, box=((-25, 25), (-30, 30), (0, 55)), res=0.25)
        sm.attractor_trails(S, sm.trajectories("lorenz", steps=300), length=200)
    sx.single("dyn", 160, 90, fig)
