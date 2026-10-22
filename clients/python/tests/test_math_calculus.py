"""Calculus: complex-step derivatives exact to rounding (and Richardson where the complex step can't go), the
secant turning into the tangent, and δ(ε) — the closed form for x² at 1, and "no δ" at a jump."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm


@pytest.mark.parametrize("f, df, x", [
    (np.sin, np.cos, 1.0),
    (np.exp, np.exp, -2.5),
    (lambda x: x**5 - 3 * x, lambda x: 5 * x**4 - 3, 1.7),
    (lambda x: np.exp(x) / np.sqrt(np.sin(x)**3 + np.cos(x)**3),            # Squire & Trapp's test function
     lambda x: np.exp(x) * (np.sin(x)**3 + np.cos(x)**3) ** -1.5
     * ((np.sin(x)**3 + np.cos(x)**3) - 1.5 * (np.sin(x)**2 * np.cos(x) - np.cos(x)**2 * np.sin(x))), 1.5),
])
def test_complex_step_is_exact_to_rounding(f, df, x):
    d = sm.derivative(f, x, method="complex")
    assert d == pytest.approx(df(x), rel=4e-16, abs=4e-16)
    # no step-size trade-off: the same answer for every tiny step
    assert sm.derivative(f, np.array([x, x])) == pytest.approx([df(x)] * 2, rel=4e-16)


def test_richardson_where_the_complex_step_cannot_go():
    # abs and maximum drop the imaginary part: auto falls back (and is still accurate away from the kink)
    assert sm.derivative(np.abs, -0.5) == pytest.approx(-1.0, abs=1e-10)
    relu3 = lambda x: np.maximum(x, 0.0) ** 3
    assert sm.derivative(relu3, 0.7) == pytest.approx(3 * 0.49, rel=1e-10)
    assert sm.derivative(np.sin, 1.0, method="richardson") == pytest.approx(np.cos(1.0), rel=1e-12)
    assert sm.derivative(np.sin, 1.0, n=2) == pytest.approx(-np.sin(1.0), rel=1e-8)
    with pytest.raises(TypeError):
        sm.derivative(np.floor, 0.5, method="complex")
    xs = np.linspace(-2, 2, 9)
    assert np.allclose(sm.derivative(np.tanh, xs), 1 / np.cosh(xs) ** 2, rtol=1e-15, atol=1e-16)


def _P():
    return sx.Plot(0, 0, 400, 240, (-1, 3), (-1, 4))


def test_secant_turns_into_the_tangent():
    f = lambda x: x**3 - x
    tg = sm.Tangent(_P(), f, x=1.0, h=1.0)
    assert tg.slope() == pytest.approx((f(2.0) - f(1.0)) / 1.0)
    slopes = [tg.slope(h=h) for h in (1.0, 0.1, 0.01, 1e-3)]
    errs = [abs(s - 2.0) for s in slopes]
    assert all(b < a for a, b in zip(errs, errs[1:])), "the secant slope converges to f'(1) = 2"
    assert tg.slope(h=0.0) == pytest.approx(2.0, rel=1e-15)
    seq = sx.Sequence()
    seq.add(tg)
    seq.play(tg.approach(0.0), duration=1)
    seq.play(tg.move(2.0), duration=1)
    seq._update_values(1.0)
    assert tg.h() == 0.0 and tg.slope() == pytest.approx(2.0)
    seq._update_values(2.0)
    assert tg.slope() == pytest.approx(11.0)
    assert len(sx.capture(tg).items) <= 12


@pytest.mark.parametrize("eps", [1.0, 0.5, 0.1, 1e-3, 1e-6])
def test_delta_of_epsilon_for_x_squared_at_1(eps):
    # |x² − 1| < ε  ⟺  √(1 − ε) < x < √(1 + ε): the right side binds, δ = √(1 + ε) − 1
    want = np.sqrt(1 + eps) - 1
    assert sm.epsilon_delta(lambda x: x**2, 1.0, eps, 1.0) == pytest.approx(want, rel=1e-12, abs=1e-15)
    ed = sm.EpsilonDelta(_P(), lambda x: x**2, a=1.0, eps=eps)
    assert ed.L == pytest.approx(1.0) and ed.delta() == pytest.approx(want, rel=1e-12, abs=1e-15)


def test_no_delta_at_a_jump_and_delta_max():
    step = lambda x: np.where(x < 0, 0.0, 1.0)
    ed = sm.EpsilonDelta(_P(), step, a=0.0, L=1.0, eps=0.3)
    assert ed.no_delta() and ed.delta() == 0.0
    assert not ed.no_delta(1.2), "with ε wider than the jump any δ works"
    assert ed.delta(1.2) == pytest.approx(ed.delta_max)
    assert sm.epsilon_delta(np.sign, 0.0, 0.3) == 0.0          # no limit: L defaults to f(0), still no δ
    hole = lambda x: np.where(x == 1.0, 5.0, x + 1)              # f(1) is off the limit: the limit is still 2
    ed2 = sm.EpsilonDelta(_P(), hole, a=1.0, eps=0.1)
    assert ed2.L == pytest.approx(2.0) and ed2.delta() == pytest.approx(0.1, rel=1e-9)


def test_epsilon_delta_on_the_timeline_with_its_lens():
    ed = sm.EpsilonDelta(_P(), lambda x: x**2, a=1.0, eps=0.5)
    lens = ed.lens((250, 130, 140, 100))
    seq = sx.Sequence()
    seq.add(ed, lens)
    seq.play(ed.shrink(0.01), duration=1)
    seq._update_values(1.0)
    assert ed.eps() == pytest.approx(0.01)
    r = lens.region
    w, h = r[2] - r[0], r[3] - r[1]
    assert w / h == pytest.approx(140 / 100) and w < 6, "the lens follows the bands in"
    assert len(sx.capture(ed).items) <= 24
