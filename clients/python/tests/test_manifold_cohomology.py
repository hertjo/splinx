"""splinx.math.manifold, cohomology pictures: diagrams light up, the chase token, fibre integration keeps every
fibre's total."""
import numpy as np
import pytest

from splinx import draw as sx


class Rec:
    def __init__(self):
        self.q = []

    def queue(self, command, **params):
        self.q.append((command, params))


@pytest.fixture
def rec(monkeypatch):
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(400, 300)
    return r


def test_diagram_and_token(rec):
    import splinx.math.manifold as mf
    D = mf.Diagram({"a": (50, 50, "$A$"), "b": (150, 50, "$B$"), "c": (150, 150, "$C$")},
                   [("a", "b", "$f$"), ("b", "c", None)])
    assert set(D.glow) == {"a", "b", "c", "a>b", "b>c"}
    D.glow["b"]._now = 1.0
    D()
    tok = mf.DiagramToken(D, ["a", "b", "c"], labels=["$x$", "$y$", "$z$"])
    tok.s._now = 1.5
    p, k = tok.where()
    assert np.allclose(p, [150, 100]) and k == 2
    tok()
    p0, e0 = D.ends("a", "b")
    assert np.allclose(p0, [50 + D.gap, 50]) and np.allclose(e0, [150 - D.gap, 50])


def test_fibre_integral_keeps_fibre_totals(rec):
    import splinx.math.manifold as mf
    w = lambda x, t: np.exp(-((x - 0.3) ** 2 / 0.1 + (t - 0.4) ** 2 / 0.2)) * (1 + x)  # noqa: E731
    fib = mf.FibreIntegral(sx.Plot(0, 0, 300, 200, (-1.5, 1.5), (-2, 2)), w)
    dt = fib.ts[1] - fib.ts[0]
    assert np.allclose(fib.spread.sum(1) * dt, fib.prof)
    assert np.allclose((fib.W - fib.spread).sum(1) * dt, 0, atol=1e-9)
    for s in (0.0, 0.5, 1.0, 1.5, 2.0):
        fib.stage._now = s
        fib()
