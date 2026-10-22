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


# ---------------------------------------------------------------- Taylor series
def test_taylor_coefficients_of_exp_are_one_over_k_factorial():
    from math import factorial
    c = sm.taylor_coeffs(np.exp, 0.0, 20)
    want = np.array([1 / factorial(k) for k in range(21)])
    assert np.allclose(c, want, rtol=1e-13, atol=0)
    # at another centre: e^a / k!
    c = sm.taylor_coeffs(np.exp, 1.5, 10)
    assert np.allclose(c, np.exp(1.5) * want[:11], rtol=1e-13)
    s = sm.taylor_coeffs(np.sin, 2.0, 5)
    assert np.allclose(s, [np.sin(2), np.cos(2), -np.sin(2) / 2, -np.cos(2) / 6, np.sin(2) / 24, np.cos(2) / 120],
                       atol=1e-15)


def test_taylor_coefficients_of_1_over_1_plus_x2_and_their_radius():
    f = lambda z: 1 / (1 + z**2)
    c = sm.taylor_coeffs(f, 0.0, 40)
    assert np.allclose(c[::2], (-1.0) ** np.arange(21), atol=1e-10) and np.abs(c[1::2]).max() < 1e-10
    assert sm.convergence_radius(f) == pytest.approx(1.0, abs=1e-6)
    assert sm.convergence_radius(f, poles=[1j, -1j]) == 1.0
    assert sm.convergence_radius(f, a=1.0, poles=[1j, -1j]) == pytest.approx(np.sqrt(2))
    assert sm.convergence_radius(f, a=1.0) == pytest.approx(np.sqrt(2), rel=0.01)
    assert sm.convergence_radius(lambda z: np.log(1 + z)) == pytest.approx(1.0, rel=0.01)
    assert sm.convergence_radius(lambda z: 1 / (2 - z)) == pytest.approx(2.0, rel=1e-6)
    assert sm.convergence_radius(np.exp) == np.inf and sm.convergence_radius(np.cos) == np.inf


def test_taylor_without_complex_numbers_falls_back_to_chebyshev():
    relu3 = lambda x: np.maximum(x, 0.0) ** 3                     # smooth near 1, but no complex evaluation
    assert np.allclose(sm.taylor_coeffs(relu3, 1.0, 4), [1, 3, 3, 1, 0], atol=1e-9)
    assert np.allclose(sm.taylor_coeffs(np.abs, 0.5, 2), [0.5, 1, 0], atol=1e-8)


def test_taylor_series_order_morphs_by_coefficients():
    P = sx.Plot(0, 0, 300, 200, (-2, 2), (-1, 2))
    ts = sm.TaylorSeries(P, lambda x: 1 / (1 + x**2), order=0)
    assert ts.R == pytest.approx(1.0, abs=1e-6)
    x = np.linspace(-0.9, 0.9, 7)
    T4, T6 = ts.poly(4), ts.poly(6)
    assert np.allclose(T6(x), 1 - x**2 + x**4 - x**6)
    # half way from 5 to 6 the x⁶ term is half in: a lerp of the coefficients
    assert np.allclose(ts.poly(5.5)(x), 0.5 * (T4(x) + T6(x)))
    assert ts.poly(3)(0.5 + 0.5j) == pytest.approx(1 - (0.5 + 0.5j) ** 2)
    # inside the interval T_n → f, outside it blows up
    f = lambda x: 1 / (1 + x**2)
    assert abs(ts.poly(30)(0.5) - f(0.5)) < 1e-8 and abs(ts.poly(30)(1.2)) > 50
    assert ts.tex(6) == "1 - x^{2} + x^{4} - x^{6}" and ts.tex(12).endswith(r"+ \cdots")
    assert sm.TaylorSeries(P, np.exp).tex(3) == r"1 + x + \frac{1}{2}x^{2} + \frac{1}{6}x^{3}"
    seq = sx.Sequence()
    seq.add(ts)
    seq.play(ts.to(8), duration=1)
    seq._update_values(1.0)
    assert ts.order() == 8 and len(sx.capture(ts).items) <= 12
    with pytest.raises(ValueError):
        ts.to(99)


def test_power_series_disc():
    P = sx.Plot(0, 0, 300, 200, (-2, 2), (-1, 2))
    Q = sx.Plot(320, 40, 140, 140, (-2, 2), (-2, 2))
    f = lambda z: 1 / (1 + z**2)
    ts = sm.TaylorSeries(P, f, order=6)
    D = sm.PowerSeriesDisc(Q, f, series=ts, poles=[1j, -1j])
    assert D.R == pytest.approx(1.0, abs=1e-6)
    assert sm.PowerSeriesDisc(Q, f, poles=[2j]).R == 2.0
    assert D.domain and not sm.PowerSeriesDisc(Q, poles=[1j], R=1).domain
    plain = sm.PowerSeriesDisc(Q, f, series=ts, poles=[1j, -1j], domain=False)   # (a raster can't be captured)
    assert len(sx.capture(plain).items) <= 16


# ---------------------------------------------------------------- integrals: FTC and Darboux
@pytest.mark.parametrize("f, a, b, want", [
    (np.sin, 0.0, np.pi, 2.0),
    (np.exp, 1.0, 0.0, 1 - np.e),                          # reversed limits
    (np.abs, -1.0, 2.0, 2.5),                              # a kink
    (lambda x: np.where(x < 0.3, 1.0, 0.0), 0.0, 1.0, 0.3),  # a step
    (lambda x: 1 / (1 + x**2), -10.0, 10.0, 2 * np.arctan(10.0)),
])
def test_integrate(f, a, b, want):
    assert sm.integrate(f, a, b) == pytest.approx(want, rel=1e-12, abs=1e-13)


def test_ftc_accumulation_matches_quadrature_and_differentiates_back_to_f():
    P = sx.Plot(0, 0, 220, 200, (-1, 6.5), (-1.5, 1.5))
    Q = sx.Plot(240, 0, 220, 200, (-1, 6.5), (-1, 4))
    f = lambda x: np.sin(x) + 0.25 * np.cos(3 * x) * x
    acc = sm.Accumulation(P, f, a=0.5, panel=Q, F0=1.0)
    assert acc.F(0.5) == pytest.approx(1.0, abs=1e-15)
    for a, b in [(0.5, 3.0), (-0.8, 6.2), (4.0, 1.0)]:
        assert acc.F(b) - acc.F(a) == pytest.approx(sm.integrate(f, a, b), rel=1e-12, abs=1e-13)
    xs = np.linspace(-0.7, 6.3, 15)
    dF = sm.derivative(acc.F, xs, method="richardson")
    assert np.allclose(dF, f(xs), atol=1e-9), "F' = f"
    seq = sx.Sequence()
    seq.add(acc)
    seq.play(acc.sweep(6.0), duration=1)
    seq._update_values(1.0)
    assert acc.x() == 6.0
    items = sx.capture(acc).items
    fills = {it.look.get("fill") for it in items}
    assert "#1EAAF3" in fills and "#6B67EE" in fills, "area above the axis sky, below violet"
    assert len(items) <= 16


def test_darboux_sums_are_ordered_and_converge():
    f = lambda x: 0.5 + 0.35 * np.sin(2 * x) + 0.1 * x
    exact = sm.integrate(f, 0, 3.2)
    gaps, lows, ups = [], [], []
    for n in (2, 4, 8, 16, 32, 64, 128):
        L, U = sm.darboux(f, 0, 3.2, n)
        assert L <= exact <= U
        lows.append(L)
        ups.append(U)
        gaps.append(U - L)
    assert all(b >= a - 1e-15 for a, b in zip(lows, lows[1:])), "refining raises L"
    assert all(b <= a + 1e-15 for a, b in zip(ups, ups[1:])), "refining lowers U"
    assert gaps[-1] < 0.05 and gaps[-1] / gaps[-2] == pytest.approx(0.5, abs=0.05), "U − L = O(1/n)"
    # a monotone function: the sums are the left and right Riemann sums exactly
    L, U = sm.darboux(np.exp, 0, 1, 10)
    x = np.linspace(0, 1, 11)
    assert L == pytest.approx(np.exp(x[:-1]).sum() / 10) and U == pytest.approx(np.exp(x[1:]).sum() / 10)
    # a step: U − L stays the jump times one cell
    L, U = sm.darboux(lambda x: np.where(x < 0.31, 0.0, 1.0), 0, 1, 10)
    assert U - L == pytest.approx(0.1)


def test_darboux_refines_on_keyed_riemann_rectangles():
    P = sx.Plot(0, 0, 400, 200, (0, 3.2), (0, 1.5))
    f = lambda x: 0.5 + 0.35 * np.sin(2 * x) + 0.1 * x
    D = sm.Darboux(P, f, 0, 3.2, n=2)
    seq = sx.Sequence()
    seq.add(D)
    seq.play(D.refine(), duration=1)
    seq.play(D.refine(2), duration=1)
    seq._update_values(0.5)
    n, lo, hi = D.heights()
    assert n == 4 and np.all(lo <= hi)
    plo, clo = np.repeat(D.bounds(0)[0], 2), D.bounds(1)[0]
    assert np.allclose(lo, (plo + clo) / 2, atol=0.02), "halves glide from the parent's height"
    seq._update_values(2.0)
    assert D.level() == 3 and D.sums() == pytest.approx(sm.darboux(f, 0, 3.2, 16))
    keys = {it.key for it in sx.capture(D).items if it.key}
    assert {"lower0", "lower1", "upper0", "upper1"} <= keys and len(keys) == 4, "keyed by the first cells"
