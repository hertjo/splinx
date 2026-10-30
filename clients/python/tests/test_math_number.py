"""splinx.math.number: primes and their spirals, times tables, the zeta function and its zeros, Gaussian primes,
Euclid's squares."""
import numpy as np
import pytest

import splinx.math as sm


def test_primes_and_primality():
    assert sm.primes(30).tolist() == [2, 3, 5, 7, 11, 13, 17, 19, 23, 29]
    assert len(sm.primes(1_000_000)) == 78498
    assert sm.primes(1).size == 0 and sm.primes(2).tolist() == [2]
    assert sm.is_prime(97) is True and sm.is_prime(91) is False
    assert sm.is_prime(np.array([0, 1, 2, 9, 11])).tolist() == [False, False, True, False, True]


def test_ulam_cells_are_a_square_spiral_without_gaps():
    xy = sm.ulam(9 * 9)
    assert xy[:10].tolist() == [[0, 0], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1], [2, -1]]
    cells = {tuple(map(int, c)) for c in xy}
    assert len(cells) == 81 and cells == {(x, y) for x in range(-4, 5) for y in range(-4, 5)}, "a 9 × 9 square, filled"
    steps = np.abs(np.diff(xy, axis=0)).sum(1)
    assert (steps == 1).all(), "each number next to the one before"


def test_sacks_and_polar_spirals():
    sq = sm.sacks(np.array([1, 4, 9, 16]))
    assert np.allclose(sq[:, 1], 0) and (sq[:, 0] > 0).all(), "the squares lie on one ray"
    pp = sm.polar_spiral([np.pi])
    assert np.allclose(pp, [[-np.pi, 0]], atol=1e-12)


def test_times_table_joins_i_to_k_i_mod_n():
    seg = sm.times_table(10, 2)
    assert seg.shape == (10, 2, 2)
    np.testing.assert_allclose(np.linalg.norm(seg, axis=2), 1.0)
    np.testing.assert_allclose(seg[3, 1], seg[6, 0], atol=1e-12)  # 3 ↦ 6
    np.testing.assert_allclose(seg[7, 1], seg[4, 0], atol=1e-12)  # 7 ↦ 14 mod 10 = 4


def test_zeta_matches_known_values():
    assert sm.zeta(2.0) == pytest.approx(np.pi ** 2 / 6, rel=1e-12)
    assert sm.zeta(4.0) == pytest.approx(np.pi ** 4 / 90, rel=1e-12)
    assert sm.zeta(-1.0) == pytest.approx(-1 / 12, abs=1e-10)
    assert sm.zeta(0.0) == pytest.approx(-0.5, abs=1e-10)
    assert abs(sm.zeta(0.5 + 14.134725141734693j)) < 1e-8
    w = sm.zeta(np.array([2.0, 3.0 + 1j]))
    assert w.shape == (2,) and w[1] == pytest.approx(1.1072144084314088 - 0.14829086717817538j, abs=1e-9)  # by direct summation


def test_the_first_zeros_on_the_critical_line():
    known = [14.134725142, 21.022039639, 25.010857580, 30.424876126, 32.935061588, 37.586178159, 40.918719012,
             43.327073281, 48.005150881, 49.773832478]
    np.testing.assert_allclose(sm.zeta_zeros(10), known, atol=1e-6)
    assert len(sm.zeta_zeros(30)) == 30
    t = np.linspace(10, 30, 50)
    assert np.allclose(sm.hardy_z(t).imag if np.iscomplexobj(sm.hardy_z(t)) else 0, 0), "Z(t) is real"


def test_gaussian_primes_and_euclid():
    g = {tuple(map(int, r)) for r in sm.gaussian_primes(3.2)}
    assert (1, 1) in g and (2, 1) in g and (3, 0) in g and (0, 3) in g
    assert (2, 0) not in g and (5, 0) not in g and (1, 0) not in g, "2 = −i(1+i)², 5 = (2+i)(2−i), 1 a unit"
    sq = sm.euclid_squares(21, 13)
    assert [s[2] for s in sq] == [13, 8, 5, 3, 2, 1, 1], "Fibonacci rectangles"
    assert sum(s[2] ** 2 for s in sq) == pytest.approx(21 * 13)
