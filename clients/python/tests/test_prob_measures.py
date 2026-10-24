"""splinx.math.prob, foundations: registration and lazy loading, seeded streams, point clouds and Gaussian mixtures
(exact pdf, score, samples, affine maps, noise), the density ramp, iso-bands, the vectorised quiver, particles and
trails, with their path budgets."""
import os
import pathlib
import re
import subprocess
import sys

import numpy as np
import pytest

import splinx
from splinx import draw as sx
from splinx.anim.morphs import _rgb, _to_oklab

PROB = pathlib.Path(splinx.__file__).parent / "math" / "prob"


class Rec:
    """A stand-in session recording the queued requests."""

    def __init__(self):
        self.q = []

    def queue(self, command, **params):
        self.q.append((command, params))

    def paths(self):
        return [p for c, p in self.q if c == "path.create"]


@pytest.fixture
def rec(monkeypatch):
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(400, 400)
    return r


# ---------------------------------------------------------------- the pack
def test_reached_as_sm_prob_and_on_sx():
    import splinx.math as sm
    import splinx.math.prob as sp
    assert sm.prob is sp and sx.GMM is sp.GMM and sx.density is sp.density and sx.Cloud is sp.Cloud
    assert sx.iso_bands is splinx.plot.iso_bands and sx.density_colors is sm.density_colors
    for name in sp.__all__:
        assert getattr(sx, name) is getattr(sp, name), name


def test_prob_loads_only_when_used_and_without_scipy():
    code = ("import sys; import splinx.math as sm; a = 'splinx.math.prob' in sys.modules; "
            "import splinx.math.prob as sp; sp.GMM.ring(4).pdf([0.0, 0.0]); "
            "print(a, 'scipy' in sys.modules)")
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True,
                         env={**os.environ, "PYTHONPATH": str(PROB.parent.parent.parent)}).stdout.split()
    assert out == ["False", "False"]
    for f in PROB.glob("*.py"):
        assert "scipy" not in f.read_text().split('"""', 2)[-1], f.name


# ---------------------------------------------------------------- streams
def test_substreams_are_reproducible_and_independent():
    import splinx.math.prob as sp
    a = sp.substream(3, "x").standard_normal(5)
    assert np.array_equal(a, sp.substream(3, "x").standard_normal(5))
    assert not np.allclose(a, sp.substream(3, "y").standard_normal(5))
    assert not np.allclose(a, sp.substream(4, "x").standard_normal(5))
    # adding another stream in between changes nothing
    sp.substream(3, "z").standard_normal(100)
    assert np.array_equal(a, sp.substream(3, "x").standard_normal(5))


def test_brownian_table_variance_and_cache():
    import splinx.math.prob as sp
    ts = np.r_[0.0, np.cumsum(np.full(50, 0.02))]
    dW = sp.brownian_table(1, ts, (4000, 2))
    assert dW.shape == (50, 4000, 2) and not dW.flags.writeable
    assert abs(dW.var() - 0.02) < 0.001
    W1 = dW.sum(0)
    assert abs(W1.var() - 1.0) < 0.05
    assert sp.brownian_table(1, ts, (4000, 2)) is dW


# ---------------------------------------------------------------- measures
def test_cloud_moments_and_affine():
    import splinx.math.prob as sp
    c = sp.Cloud([[0, 0], [2, 0], [0, 4]], [1, 1, 2])
    assert np.allclose(c.w, [0.25, 0.25, 0.5]) and np.allclose(c.mean, [0.5, 2.0])
    A = np.array([[1.0, 2.0], [0.0, 3.0]])
    d = c.affine(A, [1, -1])
    assert np.allclose(d.mean, A @ c.mean + [1, -1]) and np.allclose(d.cov, A @ c.cov @ A.T)
    for shape in (sp.Cloud.moons(200), sp.Cloud.ring(200), sp.Cloud.crescent(200), sp.Cloud.spiral(200),
                  sp.Cloud.blobs(200, [[0, 0], [1, 1]]), sp.Cloud.gaussian(200)):
        assert shape.n == 200 and shape.d == 2 and np.isfinite(shape.x).all()
    assert np.array_equal(sp.Cloud.moons(50, seed=2).x, sp.Cloud.moons(50, seed=2).x)
    with pytest.raises(ValueError):
        sp.Cloud([[0, 0]], [-1])


def test_gmm_pdf_integrates_to_one_and_matches_a_single_gaussian():
    import splinx.math.prob as sp
    g = sp.GMM([0.3, 0.7], [[-1, 0], [1.5, 0.5]], [[[0.3, 0.1], [0.1, 0.2]], [[0.5, 0], [0, 0.4]]])
    xs = np.linspace(-6, 7, 400)
    X, Y = np.meshgrid(xs, xs)
    F = g.pdf(np.stack([X, Y], -1))
    h = xs[1] - xs[0]
    assert abs(F.sum() * h * h - 1) < 1e-3
    one = sp.GMM(None, [[0.5, -1]], [[[2.0, 0.3], [0.3, 1.0]]])
    S = np.array([[2.0, 0.3], [0.3, 1.0]])
    x = np.array([1.0, 0.2])
    d = x - [0.5, -1]
    want = np.exp(-0.5 * d @ np.linalg.solve(S, d)) / (2 * np.pi * np.sqrt(np.linalg.det(S)))
    assert abs(one.pdf(x) - want) < 1e-12
    assert np.isfinite(g.logpdf([[80.0, -90.0]])).all(), "log-pdf stays finite far out"


def test_gmm_score_is_the_gradient_of_logpdf():
    import splinx.math.prob as sp
    g = sp.GMM.ring(8, 2.0, 0.3)
    P = sp.substream(0, "t").normal(0, 1.5, (20, 2))
    h = 1e-5
    fd = np.stack([(g.logpdf(P + [h, 0]) - g.logpdf(P - [h, 0])) / (2 * h),
                   (g.logpdf(P + [0, h]) - g.logpdf(P - [0, h])) / (2 * h)], 1)
    assert np.allclose(g.score(P), fd, atol=1e-5)
    g1 = sp.GMM([0.5, 0.5], [[-1.0], [2.0]], [0.2, 0.5])
    x = np.linspace(-3, 4, 9)
    fd1 = (g1.logpdf(x + h) - g1.logpdf(x - h)) / (2 * h)
    assert np.allclose(g1.score(x)[:, 0], fd1, atol=1e-5)


def test_gmm_samples_moments_and_closed_forms():
    import splinx.math.prob as sp
    g = sp.GMM([0.2, 0.8], [[0, 0], [3, 1]], [[[0.5, 0], [0, 0.5]], [[1.0, 0.4], [0.4, 0.6]]])
    x = g.sample(40000, seed=1)
    assert np.allclose(x.mean(0), g.mean, atol=0.03) and np.allclose(np.cov(x.T), g.cov, atol=0.05)
    assert np.array_equal(x, g.sample(40000, seed=1))
    A, b = np.array([[0.0, -1.0], [2.0, 0.5]]), np.array([1.0, 2.0])
    ga = g.affine(A, b)
    assert np.allclose(ga.mean, A @ g.mean + b) and np.allclose(ga.cov, A @ g.cov @ A.T)
    gc = g.convolve(0.3)
    assert np.allclose(gc.cov, g.cov + 0.3 * np.eye(2))
    r = g.responsibilities(x[:10])
    assert np.allclose(r.sum(1), 1)
    z, k = sp.substream(0, "z").standard_normal((5, 2)), np.array([0, 1, 1, 0, 1])
    assert np.allclose(g.sample_with(z, k), g.mu[k] + np.einsum("nij,nj->ni", g._chol[k], z))


# ---------------------------------------------------------------- colours
def _hue(c):
    lab = _to_oklab(_rgb(c))
    return np.degrees(np.arctan2(lab[2], lab[1])) % 360, np.hypot(lab[1], lab[2])


def test_density_ramp_starts_at_the_background_and_has_no_orange():
    import splinx.math as sm
    lut = sm.density_lut(64)
    assert "#%02X%02X%02X" % tuple(lut[0]) == sm.math_theme().bg
    for c in sm.density_colors(np.linspace(0, 1, 64)):
        h, chroma = _hue(c)
        assert chroma < 0.03 or 200 <= h <= 320, (c, h, chroma)
    L = np.array([_to_oklab(c / 255)[0] for c in lut.astype(float)])
    assert (np.diff(L) > -1e-3).all(), "the ramp only brightens"


# ---------------------------------------------------------------- iso-bands
def _loops(d):
    out = []
    for part in re.findall(r"M([^MZ]+)Z", d):
        pts = np.array([[float(v) for v in p.split(",")] for p in re.split(r"[ L]+", part.strip()) if p])
        out.append(pts)
    return out


def _signed(pts):
    x, y = pts[:, 0], pts[:, 1]
    return 0.5 * (x * np.roll(y, -1) - np.roll(x, -1) * y).sum()


def test_iso_bands_nested_closed_and_of_the_right_area():
    from splinx.plot.fields import iso_band_paths
    xs = np.linspace(-1, 1, 121)
    X, Y = np.meshgrid(xs, xs)
    F = 1 - np.hypot(X, Y)  # a cone: {F ≥ l} is the disc of radius 1 − l
    levels = [0.1, 0.4, 0.7]
    ds = iso_band_paths(F, xs, xs, levels, tol=0, min_area=0)
    areas = []
    for d, lev in zip(ds, levels):
        loops = _loops(d)
        assert d.count("M") == d.count("Z") == len(loops) == 1
        areas.append(abs(_signed(loops[0])))
        assert abs(areas[-1] - np.pi * (1 - lev) ** 2) < 2e-3
    assert areas == sorted(areas, reverse=True)
    assert iso_band_paths(F, xs, xs, [2.0])[0] == ""


def test_iso_bands_keep_holes_with_opposite_orientation():
    from splinx.plot.fields import iso_band_paths
    xs = np.linspace(-1, 1, 141)
    X, Y = np.meshgrid(xs, xs)
    F = np.exp(-((np.hypot(X, Y) - 0.6) / 0.15) ** 2)  # a ring: {F ≥ 0.5} is an annulus
    loops = _loops(iso_band_paths(F, xs, xs, [0.5], tol=0, min_area=0)[0])
    assert len(loops) == 2
    s = sorted((_signed(L) for L in loops), key=abs)
    assert s[0] * s[1] < 0, "the hole runs the other way: non-zero fill leaves it empty"
    w = 0.15 * np.sqrt(np.log(2))
    assert abs(abs(s[1]) - abs(s[0]) - np.pi * ((0.6 + w) ** 2 - (0.6 - w) ** 2)) < 5e-3


def test_iso_bands_one_path_per_level(rec):
    P = sx.Plot(0, 0, 300, 300, (-3, 3), (-3, 3))
    import splinx.math.prob as sp
    g = sp.GMM.ring(8)
    sp.density(P, g, levels=8, mode="bands")
    paths = rec.paths()
    assert 1 <= len(paths) <= 8 and all(p["closed"] for p in paths)
    fills = [p["appearance"]["fill"] for p in paths]
    assert len(set(fills)) == len(fills)
    rec.q.clear()
    assert sp.density(P, g, mode="raster") == "raster"
    assert [c for c, _ in rec.q] == ["file.place"]


# ---------------------------------------------------------------- quiver
def _old_quiver(P, X, Y, U, V, col, w=0.6, scale=None, head=3.0, min_len=0.6):
    """The loop the vectorised quiver replaced, kept as the reference."""
    X, Y, U, V = (np.asarray(a, float).ravel() for a in (X, Y, U, V))
    du = U * P.w / (P.xb - P.xa)
    dv = -V * P.h / (P.yb - P.ya)
    L = np.hypot(du, dv)
    ok = np.isfinite(L) & np.isfinite(X) & np.isfinite(Y)
    if scale is None:
        spacing = np.sqrt(P.w * P.h / max(int(ok.sum()), 1))
        top = L[ok].max() if ok.any() else 0.0
        scale = 0.9 * spacing / top if top > 0 else 1.0
    shafts, heads = [], []
    for x, y, ux, uy, l in zip(P.X(X[ok]), P.Y(Y[ok]), du[ok], dv[ok], L[ok]):
        ln = l * scale
        if ln < min_len:
            continue
        d = np.array([ux, uy]) / l
        nrm = np.array([-d[1], d[0]])
        hd = min(head, 0.45 * ln)
        a, b = np.array([x, y]), np.array([x, y]) + d * ln
        shafts.append([a, b - d * hd * 0.6])
        heads.append([b, b - d * hd + nrm * hd * 0.42, b - d * hd - nrm * hd * 0.42])
    sx.multi(shafts, stroke=col, width=w, fill=None)
    sx.multi(heads, closed=True, fill=col, stroke=None)
    return scale


@pytest.mark.parametrize("seed", range(4))
def test_vectorised_quiver_sends_exactly_what_the_loop_sent(rec, seed):
    P = sx.Plot(10, 20, 300, 200, (-2, 3), (-1, 2))
    X, Y = np.meshgrid(np.linspace(-2, 3, 17), np.linspace(-1, 2, 11))
    g = np.random.default_rng(seed)
    U, V = g.normal(size=X.shape), g.normal(size=X.shape)
    U[0, 0] = V[0, 0] = 0
    U[1, 1] = np.nan
    scale = None if seed % 2 else 13.0
    a = _old_quiver(P, X, Y, U, V, "#123456", 0.7, scale)
    old = list(rec.q)
    rec.q.clear()
    b = P.quiver(X, Y, U, V, "#123456", 0.7, scale)
    assert a == b and rec.q == old


def test_quiver_compress_and_colour_classes(rec):
    P = sx.Plot(0, 0, 200, 200, (-1, 1), (-1, 1))
    X, Y = np.meshgrid(np.linspace(-0.9, 0.9, 10), np.linspace(-0.9, 0.9, 10))
    U, V = X * 50 * np.exp(5 * X), Y  # a few enormous vectors
    P.quiver(X, Y, U, V, compress="tanh", cap=15, colors=["#1EAAF3", "#6B67EE", "#C9C6FF"])
    paths = rec.paths()
    assert len(paths) == 6
    for p in paths[0::2]:  # shafts: from the tail to just before the head, never longer than the cap
        nums = np.array([float(v) for v in re.findall(r"-?\d+\.\d+", p["d"])]).reshape(-1, 2, 2)
        assert (np.linalg.norm(nums[:, 1] - nums[:, 0], axis=1) <= 15 + 1e-6).all()


# ---------------------------------------------------------------- particles and trails
def test_particles_four_numbers_each_one_path_per_colour(rec):
    import splinx.math.prob as sp
    P = sx.Plot(0, 0, 200, 200, (-1, 1), (-1, 1))
    X = sp.substream(0, "p").uniform(-1.2, 1.2, (3000, 2))
    inside = (np.abs(X) <= 1 + 1.1 / 100).all(1)  # within r = 1.1 pt of the window
    sp.particles(P, X, groups=(X[:, 0] > 0).astype(int), colors=["#1EAAF3", "#6B67EE"])
    paths = rec.paths()
    assert len(paths) == 2
    n = sum(p["d"].count("M") for p in paths)
    assert n == inside.sum()
    for p in paths:
        assert p["appearance"]["cap"] == "round" and p["appearance"]["fill"] is None
        assert len(re.findall(r"-?\d+(?:\.\d+)?", p["d"])) == 3 * p["d"].count("M")  # x, y and the 0.01 step


def test_trails_three_fading_parts(rec):
    import splinx.math.prob as sp
    P = sx.Plot(0, 0, 200, 200, (-1, 1), (-1, 1))
    t = np.linspace(0, 1, 40)[:, None, None]
    paths = np.concatenate([np.cos(3 * t), np.sin(3 * t)], 2) * np.linspace(0.2, 0.9, 25)[None, :, None]
    sp.trails(P, paths, 20.5, length=10)
    ps = rec.paths()
    assert len(ps) == 3
    ops = [p["appearance"]["opacity"] for p in ps]
    assert ops == sorted(ops) and ops[-1] == 100
    assert all(p["d"].count("M") == 25 for p in ps)


def test_density_bands_render_on_the_engine(tmp_path):
    from splinx import Session
    import splinx.math.prob as sp
    sx.use(Session())
    sx.OUT = str(tmp_path)
    try:
        P = sx.Plot(0, 0, 200, 200, (-3, 3), (-3, 3))
        sx.single("bands", 200, 200, lambda: (sp.density(P, sp.GMM.ring(8), mode="bands"),
                                              sp.particles(P, sp.GMM.ring(8).sample(500))))
        assert (tmp_path / "bands.pdf").exists()
    finally:
        sx.session().close()
        sx._S = None
