"""The native rasteriser (splinx.native) draws exactly what numpy draws; sx.cached keeps results between runs."""
import os

import numpy as np
import pytest

from splinx import draw as sx
from splinx import native, storage
from splinx.three.scene import Scene3D


def random_triangles(n, w, h, seed):
    rng = np.random.default_rng(seed)
    c = rng.uniform([-20, -20], [w + 20, h + 20], (n, 1, 2))
    P = c + rng.normal(0, 12, (n, 3, 2))
    Z = rng.uniform(-1, 1, (n, 1)) + rng.normal(0, 0.05, (n, 3))
    Z[::7] = Z[::7].round(1)   # some exact ties between triangles
    C = rng.uniform(0, 255, (n, 3, 3))
    return P[..., 0], P[..., 1], Z, C


def numpy_only(monkeypatch):
    monkeypatch.setenv("SPLINX_NATIVE", "0")


@pytest.mark.skipif(not native.available(), reason="splinx-cli raster-serve not available")
@pytest.mark.parametrize("seed", [0, 1, 2])
def test_native_rasteriser_matches_numpy_pixel_for_pixel(monkeypatch, seed):
    w, h = 173, 121
    X, Y, Z, C = random_triangles(900, w, h, seed)

    def draw(native_on):
        monkeypatch.setenv("SPLINX_NATIVE", "1" if native_on else "0")
        S = Scene3D(w, h, res=1)
        S._opaque(X[:400], Y[:400], Z[:400], C[:400])      # into empty buffers
        S._opaque(X[400:], Y[400:], Z[400:], C[400:])      # and on top of what is there
        return S.img, S.zb

    (a, za), (b, zb_) = draw(True), draw(False)
    assert np.array_equal(a, b) and np.array_equal(za, zb_)
    assert (a[..., 3] > 0).sum() > 1000, "something was drawn"


def test_without_the_helper_numpy_draws(monkeypatch):
    numpy_only(monkeypatch)
    assert not native.available()
    S = Scene3D(40, 40, res=1)
    X, Y, Z, C = random_triangles(300, 40, 40, 5)
    S._opaque(X, Y, Z, C)
    assert S.img[..., 3].any()


def test_cached_keeps_results_and_notices_changes(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_COMPUTE_CACHE", str(tmp_path))
    calls = []

    @sx.cached
    def slow(a, scale=1.0):
        calls.append(1)
        return {"sum": float(np.sum(a) * scale), "arr": a * scale}

    a = np.arange(12.0).reshape(3, 4)
    r1 = slow(a)
    r2 = slow(a.copy())
    assert len(calls) == 1 and r2["sum"] == r1["sum"] and np.array_equal(r2["arr"], r1["arr"])
    slow(a, scale=2.0)
    a2 = a.copy()
    a2[0, 0] = -1
    slow(a2)
    assert len(calls) == 3, "other arguments compute again"
    assert len(list(tmp_path.glob("slow-*.pkl"))) == 3
    slow.compute(a)
    assert len(calls) == 4
    monkeypatch.setenv("SPLINX_CACHE", "0")
    slow(a)
    assert len(calls) == 5, "SPLINX_CACHE=0 turns it off"


def test_a_damaged_entry_is_computed_again(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_COMPUTE_CACHE", str(tmp_path))

    @sx.cached(name="twice")
    def twice(x):
        return 2 * x

    assert twice(4) == 8
    (entry,) = tmp_path.glob("twice-*.pkl")
    entry.write_bytes(b"not a pickle")
    assert twice(4) == 8 and entry.read_bytes() != b"not a pickle"


def test_the_computation_cache_has_its_own_folder_and_cap(monkeypatch):
    monkeypatch.delenv("SPLINX_COMPUTE_CACHE_MB", raising=False)
    assert storage.cap(storage.COMPUTE) == 1024 * storage.MB
    monkeypatch.setenv("SPLINX_COMPUTE_CACHE_MB", "64")
    assert storage.cap(storage.COMPUTE) == 64 * storage.MB
    assert os.path.basename(storage.cache_dir_for(storage.COMPUTE, env={"HOME": "/h"}, platform="other")) == "compute"


def test_finish_changes_the_pixels_and_neutral_does_not(tmp_path):
    """sx.finish in a still figure: the app's finish pass on the rendered pixels."""
    from splinx import Session
    import base64
    import io
    from PIL import Image

    def render(**look):
        s = Session()
        try:
            s.call("engine.execute", {"command": "file.new", "params": {"width": 60, "height": 40}})
            s.call("engine.execute", {"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 60, "height": 40,
                                                                             "appearance": {"fill": "#808080", "stroke": None}}})
            if look:
                s.call("engine.execute", {"command": "artboard.finish", "params": look})
            png = base64.b64decode(s.call("ui.render", {"scale": 1})["pngBase64"])
            return np.asarray(Image.open(io.BytesIO(png)).convert("RGB")).astype(int)
        finally:
            s.close()

    plain = render()
    assert np.array_equal(render(reset=True), plain), "neutral leaves the pixels alone"
    vig = render(vignette=0.9)
    assert vig[20, 30].sum() >= plain[20, 30].sum() - 6 and vig[2, 2].sum() < plain[2, 2].sum() - 60
    assert render(exposure=1.0)[20, 30, 0] > plain[20, 30, 0] + 20


def test_finish_presets_and_validation():
    from splinx import look
    assert set(sx.FINISH_PRESETS) >= {"film", "glow", "dream", "noir", "teal_orange", "lens", "neutral"}
    with pytest.raises(ValueError):
        sx.finish("sepia")
    with pytest.raises(ValueError):
        sx.finish("film", sparkle=1)
    assert look._camel("bloom_threshold") == "bloomThreshold"


def dof_scene():
    """Stripes: the left half near (depth 1), the right half far (depth 0)."""
    h, w = 40, 120
    img = np.zeros((h, w, 4), np.uint8)
    img[..., 3] = 255
    img[:, ::12, :3] = 255
    zb = np.where(np.arange(w)[None, :] < w // 2, 1.0, 0.0) * np.ones((h, 1))
    return img, zb


@pytest.mark.parametrize("helper", [True, False])
def test_depth_of_field_keeps_the_focus_sharp(monkeypatch, helper):
    monkeypatch.setenv("SPLINX_NATIVE", "1" if helper else "0")
    img, zb = dof_scene()
    before = img.copy()
    native.depth_of_field(img, zb, focus=1.0, depth_range=0.5, radius=6.0)
    assert np.array_equal(img[:, :50], before[:, :50]), "in focus: unchanged"
    edge = lambda a: np.abs(np.diff(a[20, 70:, 0].astype(int))).sum()  # noqa: E731
    assert edge(img) * 3 < edge(before), "out of focus: soft"


@pytest.mark.skipif(not native.available(), reason="splinx-cli raster-serve not available")
def test_depth_of_field_native_and_numpy_agree(monkeypatch):
    img, zb = dof_scene()
    zb[:, 90:] = -np.inf   # background too
    a, b = img.copy(), img.copy()
    monkeypatch.setenv("SPLINX_NATIVE", "1")
    native.depth_of_field(a, zb, 0.6, 0.5, 5.0)
    native._dof_numpy(b, zb, 0.6, 0.5, 5.0)
    assert np.abs(a.astype(int) - b.astype(int)).max() <= 2


def test_motion_blur_smears_a_moving_square(tmp_path):
    """An exported frame with motion blur averages moments over the shutter: a fast square leaves a soft trail."""
    from PIL import Image

    def scene(t):
        sx.rect(10 + 60 * t, 10, 10, 10, fill="#000000", stroke=None)

    plain = sx.Anim("mb_plain", 100, 30, scene=scene, duration=0.2, fps=10, out=str(tmp_path), loop=False)
    blur = sx.Anim("mb_blur", 100, 30, scene=scene, duration=0.2, fps=10, out=str(tmp_path), loop=False,
                   motion_blur=1.0, blur_samples=6)
    with pytest.raises(ValueError):
        sx.Anim("bad", 10, 10, scene=scene, motion_blur=2.0)
    for a in (plain, blur):
        a._prepare()
        a._render(2, 1.0, str(tmp_path / a.name), 1) if os.makedirs(tmp_path / a.name, exist_ok=True) is None else None
    alpha = lambda name: np.asarray(Image.open(tmp_path / name / "f-00002.png").convert("RGBA"))[..., 3]  # noqa: E731
    p, b = alpha("mb_plain"), alpha("mb_blur")
    assert ((p > 0) & (p < 255)).sum() < 30, "sharp: hardly any partial pixels"
    assert ((b > 20) & (b < 235)).sum() > 100, "blurred: a soft trail"
    assert b.sum() == pytest.approx(p.sum(), rel=0.1), "the same amount of square, spread out"


def test_materials_light_as_they_should():
    from splinx.three.scene import MATERIALS3D
    S = Scene3D(100, 100, az=-60, el=25, res=1)
    N = np.array([S.D, -S.D, S.R, S.U, (S.D + S.U) / np.linalg.norm(S.D + S.U)])
    base = np.tile([100.0, 150.0, 200.0], (len(N), 1))
    lit = {m: S.lit(N, base, m) for m in MATERIALS3D}
    assert np.array_equal(lit["plastic"][0], lit["plastic"][1]), "normals are turned to face the viewer"
    gold = S.lit(N, np.tile([212.0, 168.0, 75.0], (len(N), 1)), "metal")
    assert (gold[:, 0] >= gold[:, 2]).all(), "a metal's highlights keep its colour"
    assert (lit["glow"] >= base * 0.85 - 1e-9).all(), "glow is lit from within"
    dark = np.tile([20.0, 20.0, 20.0], (len(N), 1))
    assert S.lit(N, dark, "matte").max() < 40 < S.lit(N, dark, "ceramic").max(), "highlights on ceramic, none on matte"
    with pytest.raises(KeyError):
        S.lit(N, base, "velvet")


def floor_and_block():
    h, w = 60, 80
    img = np.full((h, w, 4), 200, np.uint8)
    zb = np.zeros((h, w))
    zb[20:40, 30:50] = 0.3
    return img, zb


@pytest.mark.parametrize("helper", [True, False])
def test_ambient_occlusion_shades_contacts_not_open_floor(monkeypatch, helper):
    monkeypatch.setenv("SPLINX_NATIVE", "1" if helper else "0")
    img, zb = floor_and_block()
    native.ambient_occlusion(img, zb, radius=10, reach=0.5, strength=1.0)
    assert img[30, 27, 0] < 175 and img[5, 5, 0] >= 198 and img[30, 40, 0] >= 195


def test_a_tilted_plane_does_not_shade_itself(monkeypatch):
    monkeypatch.setenv("SPLINX_NATIVE", "0")
    h, w = 50, 50
    img = np.full((h, w, 4), 200, np.uint8)
    zb = np.add.outer(np.arange(h) * 0.01, np.arange(w) * 0.004)   # one sloped surface
    native.ambient_occlusion(img, zb, radius=8, reach=0.2, strength=1.0)
    assert img[10:40, 10:40, 0].min() >= 195


def test_floor_shadow_darkens_under_the_mesh():
    S = Scene3D(200, 200, az=-90, el=89, box=((-1, 1), (-1, 1), (0, 1)), aspect=(1, 1, 0.5), res=1)
    gx, gy = np.meshgrid(np.linspace(-1, 1, 10), np.linspace(-1, 1, 10))
    S.surface(gx, gy, np.zeros_like(gx), colors=np.full(gx.shape + (3,), 200.0), material="matte")
    before = S.img.copy()
    V = np.array([[-0.2, -0.2, 0.6], [0.2, -0.2, 0.6], [0.2, 0.2, 0.6], [-0.2, 0.2, 0.6]])
    F = np.array([[0, 1, 2], [0, 2, 3]])
    S.floor_shadow(V, F, z=0.0, light=(0, 0, 1), blur=2, darkness=0.8)
    x, y, _ = S.proj_local(0, 0, 0)
    cx, cy = int(x), int(y)
    assert S.img[cy, cx, 0] < before[cy, cx, 0] - 80, "the floor under the square is in shadow"
    assert S.img[10, 10, 0] == before[10, 10, 0], "far from it: untouched"
    with pytest.raises(ValueError):
        S.floor_shadow(V, F, light=(1, 0, 0))
