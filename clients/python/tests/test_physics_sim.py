"""Simulations keep their physics: energy, speeds, lengths, flocking; histories replay; the native liquid runs."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx import native
import splinx.math as sm


def test_gas_keeps_its_temperature_and_spreads_its_speeds():
    g = sx.Gas(n=150, box=(0, 0, 300, 200), radius=3, speed=100, seed=1).run(3)
    assert g.temperature(3) == pytest.approx(g.temperature(0), rel=1e-6)
    s0, s1 = g.speeds(0), g.speeds(3)
    assert s0.std() < 1e-9 < s1.std(), "everyone starts at one speed, collisions spread them"
    x, y, w, h = g.box
    P = g.frames[-1]["pos"]
    assert (P[:, 0] >= x).all() and (P[:, 0] <= x + w).all() and (P[:, 1] >= y).all() and (P[:, 1] <= y + h).all()
    v = np.linspace(0, 500, 2001)
    assert np.trapezoid(sx.Gas.maxwell(v, 3000.0), v) == pytest.approx(1.0, abs=1e-3)


def test_nbody_conserves_energy_and_orbits():
    n = sx.NBody([[0, 0], [150, 0]], [[0, 0], [0, 3.65]], [2000, 1], softening=1).run(30)
    assert n.energy(30) == pytest.approx(n.energy(0), rel=1e-6)
    r = [np.linalg.norm(f["pos"][1] - f["pos"][0]) for f in n.frames]
    assert 100 < min(r) and max(r) < 200, "a bound orbit"


def test_double_pendulum_conserves_energy():
    p = sx.DoublePendulum(theta=(1.0, 1.2), lengths=(100, 80), masses=(1, 1)).run(5)

    def energy(s):
        t1, t2, w1, w2 = s
        (l1, l2), (m1, m2), g = p.L, p.M, p.g
        v1 = (l1 * w1) ** 2
        v2 = v1 + (l2 * w2) ** 2 + 2 * l1 * l2 * w1 * w2 * np.cos(t1 - t2)
        return 0.5 * m1 * v1 + 0.5 * m2 * v2 - g * ((m1 + m2) * l1 * np.cos(t1) + m2 * l2 * np.cos(t2))
    assert energy(p.frames[-1]["state"]) == pytest.approx(energy(p.frames[0]["state"]), rel=1e-6)


def test_cloth_hangs_at_its_own_length():
    c = sx.Cloth(16, 12, size=(160, 110), pinned="top").run(2)
    X, Y, Z = c.grid(2)
    assert Y.max() - Y.min() == pytest.approx(110, rel=0.03)
    L = np.linalg.norm(c.frames[-1]["pos"][c.springs[:, 0]] - c.frames[-1]["pos"][c.springs[:, 1]], axis=1)
    assert np.percentile(np.abs(L / c.length - 1), 99) < 0.02
    assert np.allclose(c.frames[-1]["pos"][c.pins], c.rest[c.pins]), "pins hold"


def test_particles_live_and_die_and_boids_flock():
    p = sx.Particles(emit=(0, 0), rate=200, velocity=((0, -100), 10), gravity=(0, 0), life=1.0).run(3)
    assert 150 < len(p.frames[-1]["pos"]) < 260 and p.frames[-1]["age"].max() < 1.0
    b = sx.Boids(60, box=(0, 0, 400, 300), seed=3).run(8)
    order = lambda f: np.linalg.norm((f["vel"] / np.linalg.norm(f["vel"], axis=1, keepdims=True)).mean(0))  # noqa: E731
    assert order(b.frames[-1]) > order(b.frames[0]) + 0.2, "headings line up"


def test_history_interpolates_between_frames():
    n = sx.NBody([[0, 0], [150, 0]], [[0, 0], [0, 3.65]], [2000, 1]).run(1, fps=10)
    mid = n._frame(0.05)
    assert np.allclose(mid, 0.5 * (n.frames[0]["pos"] + n.frames[1]["pos"]))
    with pytest.raises(RuntimeError):
        sx.Gas(10)._frame(0)


@pytest.mark.skipif(not native.available(), reason="splinx-cli raster-serve not available")
def test_liquid_falls_and_stays_in_its_box():
    w = sx.Liquid2D(rects=[(20, 20, 60, 60)], box=(0, 0, 300, 200), spacing=5).run(2)
    P0, P1 = w.frames[0]["pos"], w.frames[-1]["pos"]
    assert P1[:, 1].mean() > P0[:, 1].mean() + 40, "it falls"
    assert P1[:, 0].min() >= -1 and P1[:, 0].max() <= 301 and P1[:, 1].max() <= 201
    img = w.image(2, scale=0.5)
    assert img.shape == (100, 150, 4) and img[..., 3].max() > 0


def test_unroll_goes_from_surface_to_pattern_without_tearing():
    u, v = np.meshgrid(np.linspace(0, 2.5, 25), np.linspace(0, 1, 10))
    V = np.c_[np.cos(u).ravel(), np.sin(u).ravel(), v.ravel()]             # a curved strip (developable)
    idx = np.arange(V.shape[0]).reshape(10, 25)
    F = np.array([t for i in range(9) for j in range(24)
                  for t in ((idx[i, j], idx[i + 1, j], idx[i + 1, j + 1]), (idx[i, j], idx[i + 1, j + 1], idx[i, j + 1]))])
    uv = sm.flatten_patch(V, F)
    U = sm.unroll(V, F, uv)
    assert np.allclose(U.at(0), V) and np.allclose(U.at(1), U.Q)
    edges = lambda X: np.linalg.norm(X[F][:, [1, 2, 0]] - X[F], axis=2)  # noqa: E731
    for t in (0.3, 0.6):
        # faces turn rigidly and share their corners (averaged): a strip wrapped 143° stretches ≤ ~10 % on the way
        assert np.percentile(np.abs(edges(U.at(t)) / edges(V) - 1), 95) < 0.12, "close to rigid on the way"
    n = np.cross(*(U.Q[F][:, 1:] - U.Q[F][:, :1]).transpose(1, 0, 2))
    assert np.allclose(np.abs(n / np.linalg.norm(n, axis=1, keepdims=True)) @ np.abs(n[0] / np.linalg.norm(n[0])), 1, atol=1e-6), "flat at the end"
