"""Contour integrals: residues (1/z, e^z/z², 1/(z²+1) at i, e^{1/z}), exponential convergence of the trapezoid rule,
winding numbers, open paths, and the traced integral ending at 2πi Σ Res and jumping when a pole is swept."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm


@pytest.mark.parametrize("f, z0, want", [
    (lambda z: 1 / z, 0, 1),
    (lambda z: np.exp(z) / z**2, 0, 1),
    (lambda z: 1 / (z**2 + 1), 1j, -0.5j),
    (lambda z: 1 / (z**2 + 1), -1j, 0.5j),
    (lambda z: np.exp(1 / z), 0, 1),            # essential: the 1/z coefficient of Σ z^-k / k!
    (lambda z: np.cos(z) / (z - 2) ** 3, 2, -np.cos(2) / 2),
])
def test_residues(f, z0, want):
    assert sm.residue(f, z0) == pytest.approx(want, abs=1e-12)


def test_trapezoid_converges_exponentially_on_a_circle():
    f = lambda z: np.exp(z) / z**2
    err = [abs(sm.contour_integral(f, sm.circle_contour(0, 1), n) - 2j * np.pi) for n in (4, 8, 12, 16)]
    assert err[3] < 1e-13
    rates = [err[i + 1] / err[i] for i in range(3)]
    assert all(r < 1e-3 for r in rates), rates
    # an ellipse round a pole near the curve: slower (ρ closer to 1) but still geometric
    g = sm.ellipse_contour(0, 1.0, 0.5)
    h = lambda z: 1 / (z - 0.4j)
    e = [abs(sm.contour_integral(h, g, n) - 2j * np.pi) for n in (32, 64, 128, 256)]
    assert e[3] < 1e-10 and all(e[i + 1] < 0.05 * e[i] for i in range(3)), e


def test_derivative_found_spectrally_without_one():
    g = sm.circle_contour(0.3, 1.2)
    bare = lambda t: g(t)
    f = lambda z: np.sin(z) / (z - 0.1) ** 2
    want = 2j * np.pi * np.cos(0.1)
    assert sm.contour_integral(f, bare, 128) == pytest.approx(want, abs=1e-12)


def test_winding_numbers():
    assert list(sm.winding_number(sm.circle_contour(0, 1, turns=2), [0, 0.5j, 3])) == [2, 2, 0]
    assert sm.winding_number(sm.circle_contour(1, 1, turns=-1), 1.2) == -1
    t = np.linspace(0, 2 * np.pi, 400, endpoint=False)
    eight = np.sin(t) + 0.5j * np.sin(2 * t)        # a figure eight: its two lobes go round opposite ways
    assert sm.winding_number(eight, 0.5 + 0.1j) == -sm.winding_number(eight, -0.5 + 0.1j)
    assert abs(sm.winding_number(eight, 0.5 + 0.1j)) == 1 and sm.winding_number(eight, 2) == 0


def test_open_paths():
    g = lambda t: (1 - t) * (-1) + t * (2 + 1j) + 1j * t * (1 - t)
    want = ((2 + 1j) ** 3 - (-1) ** 3) / 3
    assert sm.contour_integral(lambda z: z**2, g, 24) == pytest.approx(want, abs=1e-10)
    assert sm.contour_integral(lambda z: z**2, np.array([-1, 0.3j, 2 + 1j])) == pytest.approx(want, abs=1e-12)
    # on a closed polyline round 0: 2πi
    sq = np.array([1 + 1j, -1 + 1j, -1 - 1j, 1 - 1j, 1 + 1j])
    assert sm.contour_integral(lambda z: 1 / z, sq) == pytest.approx(2j * np.pi, abs=1e-10)


def _C(lam=0.0):
    P = sx.Plot(0, 0, 270, 240, (-2.25, 2.25), (-2, 2))
    Q = sx.Plot(300, 40, 160, 160, (-4, 4), (-2, 6))

    def circle(t, l):
        return 1j * (1 - 2.2 * l) + 0.7 * np.exp(2j * np.pi * np.asarray(t, float))
    circle.d = lambda t, l: 1.4j * np.pi * np.exp(2j * np.pi * np.asarray(t, float))
    f = lambda z: np.exp(z) / (z**2 + 1)
    return sm.ContourIntegral(P, f, circle, panel=Q, poles=[1j, -1j], family=True, lam=lam), f


def test_traced_integral_ends_at_2_pi_i_times_the_residues():
    C, f = _C()
    assert np.allclose(C.res, [np.exp(1j) / 2j, np.exp(-1j) / -2j], atol=1e-12)
    t, z, I = C.samples()
    assert I[0] == 0 and I[-1] == pytest.approx(np.pi * np.exp(1j), abs=1e-9)
    assert C.expected() == pytest.approx(np.pi * np.exp(1j))
    assert list(C.inside()) == [1, 0]


def test_sweeping_a_pole_jumps_by_2_pi_i_res():
    C, f = _C()
    lams = np.linspace(0, 1, 41)
    ends = np.array([C.samples(l)[2][-1] for l in lams])
    inside = np.array([C.inside(l) for l in lams])
    for l, e, w in zip(lams, ends, inside):
        if np.min(np.abs(1j * (1 - 2.2 * l) - np.array([1j, -1j])) - 0.7) ** 2 > 0.01:  # not on a pole
            assert e == pytest.approx(2j * np.pi * np.sum(w * C.res), abs=1e-6), l
    jumps = {(tuple(a), tuple(b)) for a, b in zip(inside[:-1], inside[1:]) if tuple(a) != tuple(b)}
    assert jumps == {((1, 0), (0, 0)), ((0, 0), (0, 1))}, "leaves i, then takes −i in"


def test_trace_and_deform_on_the_timeline():
    C, f = _C()
    seq = sx.Sequence()
    seq.add(C)
    seq.play(C.trace(), duration=1)
    seq.play(C.deform(1.0), duration=1)
    seq._update_values(1.0)
    assert C.s() == 1.0 and C.lam() == 0.0
    seq._update_values(2.0)
    assert C.lam() == 1.0 and list(C.inside()) == [0, 1]
    items = sx.capture(C).items
    assert len(items) <= 24
