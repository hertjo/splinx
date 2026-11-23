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


def test_flat_rasters_match_the_output_pixels(monkeypatch):
    from splinx.math import domain
    P = sx.Plot(0, 0, 480, 270, (-2, 1), (-1, 1))
    assert domain._raster_res(P.w, P.h) == 1.0, "previewing: 1 pixel per pt"
    monkeypatch.setattr(sx, "_DOC_SIZE", (480, 270))
    assert domain._raster_res(P.w, P.h) == domain.FILE_RES == 4.0, "a document for a file: 288 dpi"
    assert sm.fractal_rgb(P, iters=60).shape == (1080, 1920, 3)
    big = domain._raster_res(4000, 3000)
    assert 4000 * 3000 * big ** 2 == pytest.approx(domain.MAX_PIXELS), "a huge box: at most MAX_PIXELS"


def test_fractals_are_area_averages_of_their_samples():
    P = sx.Plot(0, 0, 160, 90, *sm.complex_window(-0.6, 3.2, 16 / 9))
    fine = sm.fractal_rgb(P, res=2.0, supersample=1, coloring="density").astype(float)
    aa = sm.fractal_rgb(P, res=1.0, supersample=2, coloring="density").astype(float)
    assert aa.shape == (90, 160, 3)
    np.testing.assert_allclose(aa, fine.reshape(90, 2, 160, 2, 3).mean((1, 3)), atol=1.0)


def test_domain_lines_keep_their_width_in_pt():
    P = sx.Plot(0, 0, 120, 120, (-1.5, 1.5), (-1.5, 1.5))
    f = lambda z: z ** 3 - 1  # noqa: E731
    lo = sm.domain_rgb(P, f, res=1.0).astype(float)
    hi = sm.domain_rgb(P, f, res=4.0).astype(float).reshape(120, 4, 120, 4, 3).mean((1, 3))
    assert np.abs(hi - lo).mean() < 3.0, "the same picture, only sharper"


def test_bifurcation_branches_are_thin_and_chaos_is_smooth():
    P = sx.Plot(0, 0, 300, 150, (2.8, 4.0), (0, 1))
    rgb = sm.bifurcation_rgb(P, res=4.0).astype(float).sum(-1)    # 1200 × 600 pixels
    ny, nx = rgb.shape
    bg = rgb[5, 5]
    col = lambda r: rgb[:, int((r - 2.8) / 1.2 * nx)]  # noqa: E731
    for r, n in ((3.2, 2), (3.5, 4), (3.84, 3)):                  # periodic: n thin branches, dark between
        lit = np.flatnonzero(col(r) > bg + 60)
        groups = np.split(lit, np.flatnonzero(np.diff(lit) > 1) + 1)
        assert len(groups) == n, f"r = {r}: {[(g[0], g[-1]) for g in groups]}"
        assert max(len(g) for g in groups) <= 5, "about half a pt (2 px) wide, with an anti-aliased edge"
    a, b = col(3.95)[60:540], col(3.95 + 1.2 / nx)[60:540]        # chaos: neighbouring columns agree
    assert np.abs(a - b).mean() < 0.08 * a.mean()
