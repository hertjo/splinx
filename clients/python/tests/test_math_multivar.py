"""Functions of two variables: gradients perpendicular to level sets, descent that only goes down, Langevin
dynamics that samples a Gaussian mixture, the mixture's score, and surfaces with contours (cached)."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm


def _P():
    return sx.Plot(0, 0, 300, 300, (-3, 3), (-3, 3))


def f(x, y):
    return 0.5 * x**2 + 1.5 * y**2 + 0.6 * np.sin(x + 0.5 * y)


def test_gradient_is_perpendicular_to_level_sets():
    sets = sm.level_sets(_P(), f, levels=8, n=200)
    assert len(sets) == 8
    worst = 0.0
    for c, lines in sets:
        for L in lines:
            mid = (L[1:] + L[:-1]) / 2
            tan = np.diff(L, axis=0)
            gx, gy = sm.gradient(f, mid[:, 0], mid[:, 1])
            g = np.c_[gx, gy]
            ok = (np.linalg.norm(tan, axis=1) > 1e-6) & (np.linalg.norm(g, axis=1) > 1e-3)
            cos = np.abs((tan * g).sum(1))[ok] / (np.linalg.norm(tan, axis=1) * np.linalg.norm(g, axis=1))[ok]
            worst = max(worst, cos.max())
            assert np.allclose(f(L[:, 0], L[:, 1]), c, atol=2e-3), "the polylines lie on f = c"
    assert worst < 0.05


def test_gradient_complex_step_and_fallback():
    X, Y = np.array([0.3, -1.2]), np.array([0.7, 0.1])
    gx, gy = sm.gradient(f, X, Y)
    assert np.allclose(gx, X + 0.6 * np.cos(X + 0.5 * Y), rtol=1e-13)
    assert np.allclose(gy, 3 * Y + 0.3 * np.cos(X + 0.5 * Y), rtol=1e-13)
    h = lambda x, y: np.abs(x) + np.maximum(y, 0) ** 2           # no complex step: central differences
    gx, gy = sm.gradient(h, X, Y)
    assert np.allclose(gx, np.sign(X), atol=1e-8) and np.allclose(gy, 2 * np.maximum(Y, 0), atol=1e-6)


def test_descent_is_monotone_and_ascent_climbs():
    starts = np.random.default_rng(0).uniform(-2.8, 2.8, (40, 2))
    fl = sm.GradientFlow(_P(), f, starts, dt=0.02, duration=8.0)
    vals = f(fl.paths[..., 0], fl.paths[..., 1])                  # (steps + 1, n)
    assert np.all(np.diff(vals, axis=0) <= 1e-12), "f never goes up along a descent path"
    assert np.all(vals[-1] < vals[0] - 1e-3) and np.ptp(fl.paths[-1], axis=0).max() < 0.05, "all reach the minimum"
    up = sm.GradientFlow(_P(), lambda x, y: -f(x, y), starts, mode="ascent", dt=0.02, duration=1.0)
    assert np.allclose(up.paths, fl.paths[: len(up.paths)]), "ascent of −f is descent of f"
    seq = sx.Sequence()
    seq.add(fl)
    seq.play(fl.run(2.0), duration=1)
    seq._update_values(0.5)
    assert fl.time() == pytest.approx(1.0) and np.allclose(fl.positions(), fl.paths[50])
    assert len(sx.capture(fl).items) <= 4
    with pytest.raises(ValueError):
        sm.GradientFlow(_P(), f, starts, mode="sideways")


def test_langevin_on_a_mixture_score_samples_it():
    from splinx.math.prob import GMM
    # Langevin with the score at temperature 1 samples the mixture, from anywhere (overlapping modes: it mixes)
    gm = GMM([0.6, 0.4], [(-0.8, 0.0), (0.8, 0.4)], [0.81, 0.64])
    X, Y = np.array([0.1, 2.0, -1.0]), np.array([0.3, -0.5, -1.0])
    u, v = sm.planar(gm.score)(X, Y)
    assert np.allclose(np.c_[u, v], gm.score(np.c_[X, Y]))
    assert np.allclose(sm.planar(gm.logpdf)(X, Y), gm.logpdf(np.c_[X, Y]))
    starts = np.random.default_rng(3).uniform(-3, 3, (3000, 2))
    P = sx.Plot(0, 0, 300, 300, (-6, 6), (-6, 6))
    fl = sm.GradientFlow(P, field=gm, starts=starts, noise=1.0, dt=0.01, duration=6.0, seed=7)
    end = fl.paths[-1]
    assert np.allclose(end.mean(0), gm.mean, atol=0.08)
    ref = gm.sample(3000, seed=1)
    assert np.allclose(np.cov(end.T), np.cov(ref.T), atol=0.12)
    a = sm.flow_paths(gm, starts[:10], 0.01, 50, noise=1.0, seed=5)
    b = sm.flow_paths(sm.planar(gm.score), starts[:10], 0.01, 50, noise=1.0, seed=5)
    assert np.array_equal(a, b), "same seed, same paths; an object with a score is its planar score"


def test_level_sets_are_grouped_and_cached():
    from splinx.math.prob import GMM
    gm = GMM([0.5, 0.5], [(-1, 0), (1, 0.5)], 0.36)
    P = _P()
    items = sx.capture(lambda: sm.level_sets(P, sm.planar(gm.logpdf), levels=12, groups=4)).items
    assert len(items) <= 4
    from splinx.math import multivar
    n = len(multivar._LEVELS)
    sm.level_sets(P, sm.planar(gm.logpdf), levels=12)            # new wrappers each time: still a hit
    assert len(multivar._LEVELS) == n
    cols = sm.level_colors([0, 1, 2])
    assert cols[0] == "#6B67EE" and cols[-1] == "#1EAAF3"
    items = sx.capture(lambda: sm.gradient_field(P, f, n=10)).items
    assert len(items) == 2, "shafts and heads, one path each"


def test_surface_with_levels_cached():
    from splinx.math import multivar
    S = sx.Scene3D(200, 160, az=-60, el=30, box=((-3, 3), (-3, 3), (-1, 6)), res=1.0)
    d = sx.capture(lambda: sm.surface_with_levels(S, f, levels=6, n=40, place=False))
    assert 1 <= len(d.items) <= 2 and S.img[..., 3].max() == 255, "the surface is in the z-buffer image"
    n = len(multivar._SURF)
    S2 = sx.Scene3D(200, 160, az=-60, el=30, box=((-3, 3), (-3, 3), (-1, 6)), res=1.0)
    sets = sx.capture(lambda: sm.surface_with_levels(S2, f, levels=6, n=40, place=False))
    assert len(multivar._SURF) == n and np.array_equal(S2.img, S.img), "a still surface is a lookup"
