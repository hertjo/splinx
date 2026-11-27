"""Live complex functions: the native domain colouring and conformal map placed from a script."""
import numpy as np

from splinx import draw as sx
from splinx.anim import keys
from splinx.math import live as sm
from splinx.math.domain import domain_color


def test_ceval_and_zeros_poles():
    w = sm.ceval("(z^2 - a)/(z^2 + 1)", 0.5 + 0.25j, a=1 + 0.5j)
    z = 0.5 + 0.25j
    assert abs(w - (z * z - (1 + 0.5j)) / (z * z + 1)) < 1e-12
    vals = sm.ceval("1/z", np.array([0, 2]))
    assert np.isnan(vals[0]) and vals[1] == 0.5
    zeros, poles = sm.zeros_poles("(z^2 - 1)/(z^2 + 1)")
    assert sorted(round(p.real) for p, _ in zeros) == [-1, 1]
    assert sorted(round(p.imag) for p, _ in poles) == [-1, 1]
    assert all(k == 1 for _, k in zeros + poles)


def test_live_domain_and_grid(tmp_path):
    with sx.doc("live", 320, 200, out=str(tmp_path)):
        P = sx.Plot(10, 10, 300, 180, (-2, 2), (-1.2, 1.2))
        d = sm.live_domain(P, "(z^2 - a)/(z^2 + 1)", a=1, a_im=0.25, palette="perceptual", line_width=1.5)
        assert d.params == ["a"]
        d.key("a", 0, 1.0)
        d.key("a", 2, -1.0)
        assert keys.value_at(d.id, "effect:math.domainColor:/a", 1) == 0.0
        d.set(marks=True)
        g = sm.conformal_grid(P, "exp(z)", t=0, step=0.5)
        g.key("t", 0, 0.0)
        g.key("t", 3, 1.0)
        assert abs(keys.value_at(g.id, "effect:math.conformalMap:/t", 1.5) - 0.5) < 0.2
        # the Python domain_color hands a text f to the native effect
        live = domain_color(P, "z^3 - 1", live=True, phase_lines=6)
        assert live.effect == "math.domainColor"
