"""Gaussian splats: the contour table's compositing, covariance forms, 3D projection, soft rasters, SVG."""
import os
import xml.etree.ElementTree as ET

import numpy as np
import pytest

from jonzier import Session
from jonzier import check as _check
from jonzier import draw as jz
from jonzier import splats as sp


@pytest.fixture
def engine(tmp_path):
    jz.use(Session())
    jz.OUT = str(tmp_path)
    yield tmp_path
    jz.session().close()
    jz._S = None


@pytest.mark.parametrize("opacity,levels,extent", [(0.8, 7, 3.0), (1.0, 4, 2.5), (0.35, 12, 3.5)])
def test_layer_opacities_reproduce_the_gaussian_at_ring_midpoints(opacity, levels, extent):
    table = sp.levels(opacity, levels, extent)
    r = np.array([a for a, _ in table])
    assert len(table) == levels and r[0] == pytest.approx(extent) and np.all(np.diff(r) < 0)
    assert all(0 <= o <= 1 for _, o in table)
    mid = np.r_[(r[:-1] + r[1:]) / 2, r[-1] / 2]
    # over operator, one colour, outside-in: inside ring k exactly layers 1..k cover the point
    A = 0.0
    for (_, o), m in zip(table, mid):
        A = o + A * (1 - o)
        assert A == pytest.approx(opacity * np.exp(-m**2 / 2), abs=1e-5)
    assert sp.composite(table)[-1] == pytest.approx(A)


def test_covariance_forms_give_the_same_ellipses():
    sx, sy, rho = 6.0, 2.5, 0.4
    full = np.array([[sx**2, rho * sx * sy], [rho * sx * sy, sy**2]])
    a = sp.covariances([[sx, sy, rho]] * 3, 3)
    b = sp.covariances(np.stack([full] * 3), 3)
    assert np.allclose(a, b)
    assert np.allclose(sp.covariances(4.0, 2), sp.covariances([[4, 4, 0], [4, 4, 0]], 2))
    assert np.allclose(sp.covariances([1.0, 2.0], 2)[1], 4 * np.eye(2))
    # the 1σ ellipse path: its points satisfy dᵀ Σ⁻¹ d = 1 at the Bézier end points
    M = sp._axes(b)[0]
    assert np.allclose(M @ M.T, full)
    nums = [float(v) for v in sp.ellipse_path(10, 20, M).replace("M", " ").replace("C", " ").replace("Z", " ")
            .replace(",", " ").split()]
    P = np.array(nums).reshape(-1, 2)[::3] - [10, 20]
    q = np.einsum("ni,ij,nj->n", P, np.linalg.inv(full), P)
    assert np.allclose(q, 1, atol=5e-3)  # coordinates are written to 0.01 pt


def test_isotropic_3d_gaussian_projects_to_a_circle_of_the_right_radius():
    box = ((-2, 2), (0, 4), (1, 5))  # side 4 in data units
    for az, el in [(-60, 25), (30, 70), (135, -10)]:
        S = jz.Scene3D(300, 240, az, el, box, aspect=(1, 1, 1), fit="sphere")
        xy, cov, _ = S.project_splats([[0, 2, 3]], 0.5)
        r = S.s * 0.5 / 4
        assert np.allclose(cov[0], r**2 * np.eye(2), atol=1e-9)
        assert np.allclose(xy[0], [150, 120])
        # matches the projection of a 1σ point of the 3D Gaussian along the screen's right vector (it's linear)
        p = np.array([0, 2, 3]) + 0.5 * S.R
        x1, y1, _ = S.proj(p[:1], p[1:2], p[2:])
        assert np.hypot(x1[0] - 150, y1[0] - 120) == pytest.approx(r)


def test_scene_splats_are_drawn_far_to_near(monkeypatch):
    S = jz.Scene3D(200, 160, -60, 25, ((0, 1), (0, 1), (0, 1)))
    means = np.array([[0.5, 0.5, 0.5], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.9, 0.1, 0.3]])
    _, _, d = S.project_splats(means, 0.05)
    seen = {}
    monkeypatch.setattr(sp, "splats", lambda xy, cov, col, op, style, order, **kw: seen.setdefault("order", order))
    S.splats(means, 0.05, "#3B5BDB")
    assert list(seen["order"]) == list(np.argsort(d))
    assert np.all(np.diff(d[seen["order"]]) > 0), "far (small depth) first"


def test_soft_peak_alpha_is_the_opacity_at_the_mean():
    rgba, box = sp.rasterize([[50, 40]], [[8, 3, 0.5]], "#2FBF8F", 0.7, extent=3, res=4)
    i, j = np.unravel_index(np.argmax(rgba[..., 3]), rgba.shape[:2])
    x, y = box[0] + (j + 0.5) / 4, box[1] + (i + 0.5) / 4
    assert rgba[i, j, 3] == pytest.approx(0.7, abs=0.01)
    assert abs(x - 50) < 0.3 and abs(y - 40) < 0.3
    assert np.allclose(rgba[i, j, :3], [0x2F, 0xBF, 0x8F], atol=0.5)
    assert rgba[0, 0, 3] == 0, "cut at extent σ"
    # two overlapping splats, the later on top
    rgba, _ = sp.rasterize([[0, 0], [0, 0]], [4, 4], ["#FF0000", "#0000FF"], 1.0, res=2, order=[0, 1])
    c = rgba[rgba.shape[0] // 2, rgba.shape[1] // 2]
    assert c[2] > 250 and c[0] < 5


def test_soft_scene_splats_skip_pixels_behind_a_surface():
    S = jz.Scene3D(200, 160, -60, 60, ((0, 1), (0, 1), (0, 1)))
    X, Y = np.meshgrid(np.linspace(0, 1, 8), np.linspace(0, 1, 8))
    S.surface(X, Y, np.full_like(X, 0.5))
    xy, cov, d = S.project_splats([[0.5, 0.5, 0.3], [0.5, 0.5, 0.8]], 0.04)
    box = (0, 0, 200, 160)
    behind, _ = sp.rasterize(xy[:1], cov[:1], "#000000", 1, res=S.res, box=box, depth=d[:1], zbuf=S.zb)
    front, _ = sp.rasterize(xy[1:], cov[1:], "#000000", 1, res=S.res, box=box, depth=d[1:], zbuf=S.zb)
    assert behind[..., 3].max() == 0 and front[..., 3].max() > 0.9


def test_end_to_end_figure_writes_a_pdf(engine):
    rng = np.random.default_rng(1)
    means = rng.uniform(30, 170, (12, 2))
    covs = np.c_[rng.uniform(4, 12, 12), rng.uniform(2, 6, 12), rng.uniform(-0.8, 0.8, 12)]

    def draw():
        jz.splats(means, covs, ["#3B5BDB", "#2FBF8F", "#7048E8"] * 4, outline=True)
        jz.splats(means + 200, covs, "#3B5BDB", style="soft", opacity=rng.uniform(0.3, 1, 12))
        S = jz.Scene3D(160, 140, -50, 25, ((0, 1), (0, 1), (0, 1)), ox=400)
        t = np.linspace(0, 1, 20)
        S.splats(np.c_[t, t, t], 0.03, "#7048E8", style="soft")
        S.splats(np.c_[t, 1 - t, t], 0.03, "#2FBF8F", levels=4)
        kinds = [it.kind for it in _check.items()]
        assert kinds.count("shape") == 12 + 20 and kinds.count("image") == 2

    jz.single("splats", 560, 420, draw)
    pdf = os.path.join(engine, "splats.pdf")
    assert os.path.getsize(pdf) > 2000 and open(pdf, "rb").read(5) == b"%PDF-"


def test_svg_splat_is_xml_with_an_elliptical_gradient():
    snippet = sp.svg_splat(40, 30, [[25, 6], [6, 4]], "#7048E8", 0.8, id="s1")
    root = ET.fromstring(f'<svg xmlns="http://www.w3.org/2000/svg">{snippet}</svg>')
    ns = "{http://www.w3.org/2000/svg}"
    g = root.find(f"{ns}defs/{ns}radialGradient")
    assert g is not None and g.get("gradientTransform").startswith("matrix(")
    stops = g.findall(f"{ns}stop")
    ops = [float(s.get("stop-opacity")) for s in stops]
    assert len(stops) >= 8 and ops[0] == pytest.approx(0.8) and ops[-1] == 0 and ops == sorted(ops, reverse=True)
    a, b, c, d, e, f = map(float, g.get("gradientTransform")[7:-1].split())
    M = np.array([[a, c], [b, d]])
    assert np.allclose(M @ M.T, [[25, 6], [6, 4]], atol=1e-3) and (e, f) == (40, 30)
    assert root.find(f"{ns}rect").get("fill") == "url(#s1)"
    # same for the other covariance forms
    assert "gradientTransform" in sp.svg_splat(0, 0, 3.0, "#000000") + sp.svg_splat(0, 0, (3, 2, 0.1), "#000000")
