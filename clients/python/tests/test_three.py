"""jz.Scene3D: hidden lines against shaded surfaces; camera paths."""
import os

import numpy as np
import pytest

from jonzier import Session
from jonzier import draw as jz
from jonzier.three import _box_blur

BOX = ((0, 1), (0, 1), (0, 1))


@pytest.fixture(autouse=True)
def engine(tmp_path):
    jz.use(Session())
    jz.OUT = str(tmp_path)
    yield tmp_path
    jz.session().close()
    jz._S = None


def plane(z, n=8):
    X, Y = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n))
    return X, Y, np.full_like(X, z)


def test_lines_behind_a_surface_are_hidden():
    S = jz.Scene3D(200, 160, -60, 60, BOX)
    S.surface(*plane(0.5))
    t = np.linspace(0.2, 0.8, 50)
    assert S.visible(t, t, np.full_like(t, 0.9)).all(), "above the plane, seen from above"
    assert not S.visible(t, t, np.full_like(t, 0.4)).any(), "just below it"
    assert S.visible_runs(t, t, np.full_like(t, 0.4)) == []
    # a vertical line through the plane: only its upper half shows
    runs = S.visible_runs(np.full(50, 0.5), np.full(50, 0.5), np.linspace(0, 1, 50))
    assert len(runs) == 1 and 20 <= len(runs[0]) <= 30


def test_without_surfaces_everything_is_visible():
    S = jz.Scene3D(200, 160, 30, 20, BOX)
    assert S.visible([0, 1], [0, 1], [0, 1]).all()


def test_sphere_fit_keeps_the_scale_during_an_orbit():
    scales = {round(jz.Scene3D(200, 160, camera=jz.orbit(t), box=BOX, fit="sphere").s, 6) for t in np.linspace(0, 1, 9)}
    assert len(scales) == 1
    boxed = {round(jz.Scene3D(200, 160, camera=jz.orbit(t), box=BOX).s, 3) for t in np.linspace(0, 1, 9)}
    assert len(boxed) > 1, "box fit refits at each angle"
    S = jz.Scene3D(200, 160, camera=jz.orbit(0.3), box=BOX, fit="sphere")
    sx, sy, _ = S.proj_local(0.5, 0.5, 0.5)
    assert np.allclose([sx, sy], [100, 80]), "the box centre sits in the middle"


def test_orbit_loops_and_bobs():
    a, b = jz.orbit(0, az0=-60, el=25, bob=10), jz.orbit(1, az0=-60, el=25, bob=10)
    assert b.az - a.az == 360 and abs(b.el - a.el) < 1e-9
    assert abs(jz.orbit(0.25, el=25, bob=10).el - 35) < 1e-9


def test_camera_path_passes_through_keys_smoothly():
    keys = [(0, jz.Camera(-60, 20)), (0.4, jz.Camera(0, 40, 1.5)), (1, jz.Camera(90, 10))]
    for t, c in keys:
        got = jz.camera_path(keys, t)
        assert np.allclose(got._vec(), c._vec())
    ts = np.linspace(0, 1, 401)
    az = np.array([jz.camera_path(keys, t).az for t in ts])
    v = np.diff(az)
    assert np.max(np.abs(np.diff(v))) < 0.05, "velocity has no jumps"
    assert max(abs(v[0]), abs(v[-1])) < 0.02 * np.abs(v).max(), "eases in and out"
    assert jz.camera_path(keys, -1).az == -60 and jz.camera_path(keys, 2).az == 90


def test_box_blur_matches_a_direct_mean():
    a = np.random.default_rng(0).random((7, 9))
    got = _box_blur(a, (3, 1))
    pad = np.pad(a, ((1, 1), (0, 0)), mode="edge")
    assert np.allclose(got, (pad[:-2] + pad[1:-1] + pad[2:]) / 3)


def test_a_whole_figure(engine):
    X, Y = np.meshgrid(np.linspace(-2, 2, 30), np.linspace(-2, 2, 30))
    Z = np.exp(-(X**2 + Y**2))

    def draw():
        S = jz.Scene3D(220, 170, -55, 28, ((-2, 2), (-2, 2), (0, 1)), ox=0, oy=0)
        S.surface(X, Y, Z)
        S.floor()
        S.place()
        S.mesh(X, Y, Z, every=(5, 5))
        t = np.linspace(-2, 2, 100)
        S.lines([(t, np.zeros_like(t), np.exp(-t**2))], "#0500b5", 1.2)
        S.dots([0], [0], [1.0], 2.5, "#0500b5")
        S.axes_labels("$x$", "$y$", "$u$")
        assert S.img[..., 3].any(), "the surface was rasterized"

    jz.single("bump", 220, 170, draw)
    assert os.path.getsize(engine / "bump.pdf") > 5000


def test_axis_labels_clear_their_edges_at_any_angle(engine):
    def draw():
        for k, az in enumerate(range(-180, 180, 30)):
            S = jz.Scene3D(120, 100, az, 25, BOX, ox=120 * (k % 6), oy=100 * (k // 6))
            S.floor()
            S.axes_labels("$x$", "$y$", "$z$")
        assert [m for m in jz.check() if not m.startswith("tiny")] == []

    jz.single("angles", 720, 200, draw)


def test_an_axis_seen_end_on_gets_no_label(engine):
    def draw():
        jz.Scene3D(200, 160, 0, 0, BOX).axes_labels("$x$", "$y$", "$z$")
        assert [it.label for it in jz._check.items() if it.kind == "text"] == ["$y$", "$z$"]

    jz.single("endon", 200, 160, draw)
