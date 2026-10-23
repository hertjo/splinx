"""splinx.math.manifold, Moser: the Poisson solve, the vector field, and ψ_t*ω_t = ω₀ (equal masses of image cells)."""
import time

import numpy as np
import pytest

from splinx import draw as sx

F = lambda x, y: 1 + 0.6 * np.cos(2 * np.pi * x) * np.cos(2 * np.pi * (y - 0.2)) + 0.3 * np.sin(2 * np.pi * y)  # noqa: E731


def test_poisson_solve():
    import splinx.math.manifold as mf
    m = mf.MoserFlow(F, n=64)
    lap = (np.roll(m.phi, 1, 0) + np.roll(m.phi, -1, 0) + np.roll(m.phi, 1, 1) + np.roll(m.phi, -1, 1) - 4 * m.phi) * 64 ** 2
    assert np.abs(lap - (m.F - 1)).max() < 0.02


def test_moser_cells_have_equal_mass():
    import splinx.math.manifold as mf
    m = mf.MoserFlow(F, n=64, steps=80)
    for t in (0.5, 1.0):
        M = m.cell_masses(t, k=4)
        assert np.allclose(M, 1 / 16, rtol=0.03), M
    assert np.allclose(m.positions(np.array([[0.3, 0.4]]), 0.0), [[0.3, 0.4]])


def test_view_draws_cheaply(monkeypatch):
    import splinx.math.manifold as mf

    class Rec:
        q = []

        def queue(self, command, **params):
            self.q.append((command, params))
    monkeypatch.setattr(sx, "session", lambda: Rec())
    sx._check.begin(300, 300)
    m = mf.MoserFlow(F, n=64)
    v = mf.MoserView(sx.Plot(0, 0, 300, 300, (0, 1), (0, 1)), m, k=10)
    v.time._now = 0.6
    v()
    t0 = time.perf_counter()
    v()
    assert time.perf_counter() - t0 < 0.03
