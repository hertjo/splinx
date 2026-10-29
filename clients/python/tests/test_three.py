"""sx.Scene3D: hidden lines against shaded surfaces; camera paths."""
import os

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.three import _box_blur

BOX = ((0, 1), (0, 1), (0, 1))


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def plane(z, n=8):
    X, Y = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n))
    return X, Y, np.full_like(X, z)


def test_lines_behind_a_surface_are_hidden():
    S = sx.Scene3D(200, 160, -60, 60, BOX)
    S.surface(*plane(0.5))
    t = np.linspace(0.2, 0.8, 50)
    assert S.visible(t, t, np.full_like(t, 0.9)).all(), "above the plane, seen from above"
    assert not S.visible(t, t, np.full_like(t, 0.4)).any(), "just below it"
    assert S.visible_runs(t, t, np.full_like(t, 0.4)) == []
    # a vertical line through the plane: only its upper half shows
    runs = S.visible_runs(np.full(50, 0.5), np.full(50, 0.5), np.linspace(0, 1, 50))
    assert len(runs) == 1 and 20 <= len(runs[0]) <= 30


def test_without_surfaces_everything_is_visible():
    S = sx.Scene3D(200, 160, 30, 20, BOX)
    assert S.visible([0, 1], [0, 1], [0, 1]).all()


def test_sphere_fit_keeps_the_scale_during_an_orbit():
    scales = {round(sx.Scene3D(200, 160, camera=sx.orbit(t), box=BOX, fit="sphere").s, 6) for t in np.linspace(0, 1, 9)}
    assert len(scales) == 1
    boxed = {round(sx.Scene3D(200, 160, camera=sx.orbit(t), box=BOX).s, 3) for t in np.linspace(0, 1, 9)}
    assert len(boxed) > 1, "box fit refits at each angle"
    S = sx.Scene3D(200, 160, camera=sx.orbit(0.3), box=BOX, fit="sphere")
    qx, qy, _ = S.proj_local(0.5, 0.5, 0.5)
    assert np.allclose([qx, qy], [100, 80]), "the box centre sits in the middle"


def test_orbit_loops_and_bobs():
    a, b = sx.orbit(0, az0=-60, el=25, bob=10), sx.orbit(1, az0=-60, el=25, bob=10)
    assert b.az - a.az == 360 and abs(b.el - a.el) < 1e-9
    assert abs(sx.orbit(0.25, el=25, bob=10).el - 35) < 1e-9


def test_camera_path_passes_through_keys_smoothly():
    keys = [(0, sx.Camera(-60, 20)), (0.4, sx.Camera(0, 40, 1.5)), (1, sx.Camera(90, 10))]
    for t, c in keys:
        got = sx.camera_path(keys, t)
        assert np.allclose(got._vec(), c._vec())
    ts = np.linspace(0, 1, 401)
    az = np.array([sx.camera_path(keys, t).az for t in ts])
    v = np.diff(az)
    assert np.max(np.abs(np.diff(v))) < 0.05, "velocity has no jumps"
    assert max(abs(v[0]), abs(v[-1])) < 0.02 * np.abs(v).max(), "eases in and out"
    assert sx.camera_path(keys, -1).az == -60 and sx.camera_path(keys, 2).az == 90



def test_camera_path_holds_between_equal_keys():
    a, b = sx.Camera(-60, 20), sx.Camera(30, 40, 1.5)
    keys = [(0, a), (0.3, b), (0.7, b), (1, a)]
    for t in np.linspace(0.3, 0.7, 41):
        assert np.allclose(sx.camera_path(keys, t)._vec(), b._vec(), atol=1e-12), "no drift in a hold"
    # keys without equal neighbours keep their path
    keys = [(0, sx.Camera(-60, 20)), (0.4, sx.Camera(0, 40, 1.5)), (1, sx.Camera(90, 10))]
    assert sx.camera_path(keys, 0.7).az == pytest.approx(56.25)
    m = [sx.camera_path([(0, sx.Camera(0)), (0.5, sx.Camera(80)), (1, sx.Camera(90))], t, monotone=True).az
         for t in np.linspace(0, 1, 101)]
    assert max(m) <= 90 + 1e-9 and np.all(np.diff(m) >= -1e-9), "monotone: no overshoot"

def test_box_blur_matches_a_direct_mean():
    a = np.random.default_rng(0).random((7, 9))
    got = _box_blur(a, (3, 1))
    pad = np.pad(a, ((1, 1), (0, 0)), mode="edge")
    assert np.allclose(got, (pad[:-2] + pad[1:-1] + pad[2:]) / 3)


def test_a_whole_figure(engine):
    X, Y = np.meshgrid(np.linspace(-2, 2, 30), np.linspace(-2, 2, 30))
    Z = np.exp(-(X**2 + Y**2))

    def draw():
        S = sx.Scene3D(220, 170, -55, 28, ((-2, 2), (-2, 2), (0, 1)), ox=0, oy=0)
        S.surface(X, Y, Z)
        S.floor()
        S.place()
        S.mesh(X, Y, Z, every=(5, 5))
        t = np.linspace(-2, 2, 100)
        S.lines([(t, np.zeros_like(t), np.exp(-t**2))], "#0500b5", 1.2)
        S.dots([0], [0], [1.0], 2.5, "#0500b5")
        S.axes_labels("$x$", "$y$", "$u$")
        assert S.img[..., 3].any(), "the surface was rasterized"

    sx.single("bump", 220, 170, draw)
    assert os.path.getsize(engine / "bump.pdf") > 5000


def test_axis_labels_clear_their_edges_at_any_angle(engine):
    def draw():
        for k, az in enumerate(range(-180, 180, 30)):
            S = sx.Scene3D(120, 100, az, 25, BOX, ox=120 * (k % 6), oy=100 * (k // 6))
            S.floor()
            S.axes_labels("$x$", "$y$", "$z$")
        assert [m for m in sx.check() if not m.startswith("tiny")] == []

    sx.single("angles", 720, 200, draw)


def test_an_axis_seen_end_on_gets_no_label(engine):
    def draw():
        sx.Scene3D(200, 160, 0, 0, BOX).axes_labels("$x$", "$y$", "$z$")
        assert [it.label for it in sx._check.items() if it.kind == "text"] == ["$y$", "$z$"]

    sx.single("endon", 200, 160, draw)


def test_solids_fill_the_z_buffer_where_they_are():
    B = ((-1, 1), (-1, 1), (-1, 1))
    for draw in (lambda S: S.sphere((0, 0, 0), 0.6), lambda S: S.torus((0, 0, 0), 0.6, 0.25),
                 lambda S: S.cylinder((0, 0, -0.5), 0.5, 1.0), lambda S: S.cone((0, 0, -0.5), 0.5, 1.0),
                 lambda S: S.cuboid((0, 0, 0), 0.8)):
        S = sx.Scene3D(200, 160, -60, 25, B, aspect=(1, 1, 1))
        draw(S)
        covered = np.isfinite(S.zb).mean()
        assert 0.02 < covered < 0.9
    S = sx.Scene3D(200, 160, -60, 25, B, aspect=(1, 1, 1))
    S.sphere((0, 0, 0), 0.6, color="#ff0000")
    assert not S.visible([0], [0], [0.0]).any(), "the centre is hidden inside the sphere"
    assert S.visible([0], [0], [0.95]).all(), "a point above it shows"


@pytest.mark.parametrize("chunk", [None, 37])
def test_opaque_surfaces_rasterize_at_once_as_one_by_one(chunk):
    def build(one_by_one):
        S = sx.Scene3D(160, 110, az=-50, el=30, box=((-3, 3), (-3, 3), (-1.5, 1.5)))
        if chunk:
            S._CHUNK = chunk
        if one_by_one:
            S._opaque = lambda X, Y, Z, C: [S._tri(list(zip(X[i], Y[i])), Z[i], C[i], 255) for i in range(len(X))]
        u, v = np.meshgrid(np.linspace(-3, 3, 24), np.linspace(-3, 3, 18))
        S.surface(u, v, np.sin(u) * np.cos(v))
        S.sphere((0.5, 0.2, 0.3), 1.2, n=16)
        S.cuboid((-1.5, -1.5, 0), 0.8)
        return S

    a, b = build(True), build(False)
    assert np.array_equal(a.zb, b.zb) and np.array_equal(a.img, b.img), "the same pixels, nearest first"
    assert (b.img[..., 3] == 255).sum() > 1000


def test_two_sided_surfaces_show_each_side_in_its_colour():
    from splinx.three.scene import Scene3D
    u, v = np.meshgrid(np.linspace(-1, 1, 40), np.linspace(-1, 1, 40), indexing="ij")
    flat = np.zeros_like(u)

    def seen(el):
        S = Scene3D(100, 100, az=-60, el=el, box=((-1, 1), (-1, 1), (-1, 1)))
        S.surface(u, v, flat, two_sided=("#FF0000", "#0000FF"), shade=0.0, smooth=(1, 1))
        px = S.img[S.img[..., 3] > 0][:, :3].astype(float)
        return px[:, 0].mean(), px[:, 2].mean()
    r, b = seen(40)        # from above: ∂u × ∂v = +z faces the viewer, the front
    assert r > 200 and b < 60
    r, b = seen(-40)       # from below: the back
    assert b > 200 and r < 60


def test_a_moebius_band_shows_both_colours_on_one_sheet():
    from splinx.three.scene import Scene3D
    t, s = np.meshgrid(np.linspace(0, 2 * np.pi, 160), np.linspace(-0.35, 0.35, 16), indexing="ij")
    X = (1 + s * np.cos(t / 2)) * np.cos(t)
    Y = (1 + s * np.cos(t / 2)) * np.sin(t)
    Z = s * np.sin(t / 2)
    S = Scene3D(200, 200, az=-60, el=35, box=((-1.4, 1.4), (-1.4, 1.4), (-1, 1)))
    S.surface(X, Y, Z, two_sided=("#FF0000", "#0000FF"), shade=0.0, smooth=(1, 1))
    px = S.img[S.img[..., 3] > 0][:, :3].astype(float)
    red = ((px[:, 0] > 200) & (px[:, 2] < 60)).mean()
    blue = ((px[:, 2] > 200) & (px[:, 0] < 60)).mean()
    assert red > 0.2 and blue > 0.2


def test_surface_colours_a_grid_of_values_by_the_stops():
    u, v = np.meshgrid(np.linspace(0, 1, 30), np.linspace(0, 1, 30))
    S = sx.Scene3D(200, 160, -60, 60, BOX)
    S.surface(u, v, np.full_like(u, 0.5), colors=u, stops=[(0, "#FF0000"), (1, "#0000FF")], shade=0.0, smooth=(1, 1))
    img = S.img[..., :3][S.img[..., 3] > 0].astype(int)
    assert (img[:, 0] > 200).any() and (img[:, 2] > 200).any(), "both ends of the stops are drawn"
    with pytest.raises(ValueError, match="grid of values"):
        S.surface(u, v, u, colors=np.zeros((5, 5)))
