"""3D arrows in a Scene3D: shaft and cone in the z-buffer (hidden by and hiding surfaces), vector silhouettes drawn
far to near, sizes in pt whatever the box, and vector fields of them."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx

BOX = ((-1, 1), (-1, 1), (-1, 1))


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def scene(az=-60, el=25, **kw):
    return sx.Scene3D(240, 200, az, el, BOX, aspect=(1, 1, 1), **kw)


def test_an_arrow_fills_the_z_buffer_along_its_length_with_a_wider_tip():
    S = scene(az=-90, el=0)  # seen from the front: x runs right, z up
    S.arrow((-0.8, 0, 0), (0.8, 0, 0), color="#1EAAF3", width=2.0, tip=12, tip_width=8)
    cov = np.isfinite(S.zb)
    assert cov.any()
    cols = np.where(cov.any(0))[0]
    x0, _, _ = S.proj_local(-0.8, 0, 0)
    x1, _, _ = S.proj_local(0.8, 0, 0)
    assert abs(cols[0] / S.res - x0) < 1.5 and abs(cols[-1] / S.res - x1) < 1.5, "from the start to the tip"
    thick = cov.sum(0) / S.res  # pt covered per column
    shaft = np.median(thick[cols[0] + 5: int((x1 - 14) * S.res)])
    tipw = thick[int((x1 - 11.5) * S.res)]
    assert 1.5 < shaft < 2.6, f"the shaft is ~2 pt thick, not {shaft}"
    assert 6.0 < tipw < 8.6, f"the tip's base is ~8 pt wide, not {tipw}"
    # lit: the colour varies across the shaft (shaded round), and it's the arrow's hue
    img = S.img[cov]
    assert img[:, 2].mean() > img[:, 0].mean(), "blue"
    assert len(np.unique(img[:, :3], axis=0)) > 8, "shaded, not flat"


def test_sizes_are_in_points_whatever_the_box_units():
    a = sx.Scene3D(240, 200, -90, 0, ((-1, 1),) * 3, aspect=(1, 1, 1))
    b = sx.Scene3D(240, 200, -90, 0, ((-100, 100), (-1, 1), (0, 5)), aspect=(1, 1, 1))
    a.arrow((-0.5, 0, 0), (0.5, 0, 0), width=2, tip=8)
    b.arrow((-50, 0, 2.5), (50, 0, 2.5), width=2, tip=8)
    assert abs(np.isfinite(a.zb).sum() - np.isfinite(b.zb).sum()) < 0.03 * np.isfinite(a.zb).sum()


def test_arrows_and_surfaces_hide_each_other():
    S = scene(el=60)
    X, Y = np.meshgrid(np.linspace(-1, 1, 6), np.linspace(-1, 1, 6))
    S.surface(X, Y, np.zeros_like(X), colors=np.full(X.shape + (3,), 200.0))
    S.arrow((0.3, 0.3, -0.9), (0.3, 0.3, -0.2), color="#FF0000")  # under the plane: hidden
    assert not (S.img[..., 0] > S.img[..., 1] + 60).any()
    S.arrow((-0.3, -0.3, 0.05), (-0.3, -0.3, 0.9), color="#FF0000")  # standing on it: shows
    assert (S.img[..., 0] > S.img[..., 1] + 60).sum() > 30


def test_short_arrows_keep_their_proportions_and_zero_ones_are_skipped():
    S = scene(az=-90, el=0)
    S.arrows([(0, 0, 0), (0.2, 0, 0)], vectors=[(0.05, 0, 0), (0, 0, 0)], tip=10)
    cols = np.where(np.isfinite(S.zb).any(0))[0]
    length = (cols[-1] - cols[0]) / S.res
    assert 0 < length < S.s * 0.05 + 2, "the tip shrinks to fit a short arrow"


def test_many_arrows_rasterize_in_one_pass(monkeypatch):
    S = scene()
    calls = []
    real = S._opaque
    monkeypatch.setattr(S, "_opaque", lambda *a: (calls.append(len(a[0])), real(*a)))
    rng = np.random.default_rng(1)
    P = rng.uniform(-0.8, 0.8, (60, 3))
    S.arrows(P, vectors=rng.normal(0, 0.2, (60, 3)), color=["#1EAAF3", "#9C9AE8"] * 30)
    every = 60 * (3 + 3) * 2 * 16  # per arrow: 3 shaft bands, the cap, the cone's base and the cone; 16 quads each
    assert len(calls) == 1 and 0.35 * every < calls[0] < 0.7 * every, "one batch, the triangles facing away left out"


def test_culling_back_faces_changes_no_pixel_that_matters(monkeypatch):
    import splinx.three.arrows as A
    rng = np.random.default_rng(3)
    P, V = rng.uniform(-0.8, 0.8, (40, 3)), rng.normal(0, 0.3, (40, 3))
    out = []
    for cull in (False, True):
        monkeypatch.setattr(A, "CULL", cull)
        S = scene()
        S.arrows(P, vectors=V, color=["#1EAAF3", "#9C9AE8"] * 20)
        out.append(S)
    a, b = np.isfinite(out[0].zb), np.isfinite(out[1].zb)
    assert (a != b).mean() < 0.002, "the same coverage (but for a few silhouette pixels)"
    same = (np.abs(out[0].img.astype(int) - out[1].img.astype(int)).max(-1) <= 2)[a & b]
    assert same.mean() > 0.995


def test_vector_arrows_are_silhouettes_drawn_far_to_near(engine):
    def draw():
        S = scene()
        S.arrows([(0, -0.8, 0), (0, 0.8, 0)], vectors=[(0.5, 0, 0.3), (0.5, 0, 0.3)], color=["#1EAAF3", "#ECE9FF"],
                 render="vector", width=3, tip=10, tip_width=7)
        d = sx.capture(lambda: S.arrows([(0, -0.8, 0), (0, 0.8, 0)], vectors=[(0.5, 0, 0.3)] * 2,
                                        color=["#1EAAF3", "#ECE9FF"], render="vector"))
        assert 4 <= len(d.items) <= 6, "a shaft and a cone each (and the cone's base when it faces the viewer)"
        # az=-60: the camera looks from -y, so the arrow at y=+0.8 is farther and drawn first
        first_white = next(i for i, it in enumerate(d.items) if int(it.look["fill"][1:3], 16) > 0xB0)
        assert first_white == 0, "the far (white) arrow is drawn first"

    sx.single("vecarrows", 240, 200, draw)


def test_vector_arrows_behind_a_surface_are_left_out():
    S = scene(el=60)
    X, Y = np.meshgrid(np.linspace(-1, 1, 6), np.linspace(-1, 1, 6))
    S.surface(X, Y, np.zeros_like(X))
    d = sx.capture(lambda: S.arrows([(0, 0, -0.8), (0, 0, 0.2)], vectors=[(0.3, 0, 0)] * 2, render="vector"))
    assert 2 <= len(d.items) <= 3, "only the arrow above the plane"


def test_field_puts_an_arrow_at_every_grid_point_coloured_by_length(monkeypatch):
    S = scene()
    seen = {}
    import splinx.three.arrows as A
    real = A.arrows
    monkeypatch.setattr(A, "arrows", lambda S_, starts, **kw: (seen.update(starts=starts, **kw), real(S_, starts, **kw)))
    scale = S.field(lambda X, Y, Z: (-Y, X, np.zeros_like(Z)), n=3)
    assert len(seen["starts"]) == 27 and scale > 0
    lens = np.linalg.norm(seen["vectors"], axis=1)
    assert lens.max() <= 0.9 * (2 / 3) + 1e-9, "the longest spans 0.9 of a grid step"
    assert len(set(map(tuple, seen["color"]))) > 1, "colours follow the length"
    assert np.isfinite(S.zb).any()
