"""The Riemann sphere: stereographic round trips and conformality, lines to circles through N, unitary Möbius maps
as rotations, Möbius flows as groups, the lift along projection rays, and the colour loop twice round 0 and ∞."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm

rng = np.random.default_rng(7)


def test_stereo_round_trips_and_landmarks():
    z = rng.normal(size=200) * 3 + 1j * rng.normal(size=200) * 3
    assert np.allclose(sm.stereo(sm.stereo_inv(z)), z, rtol=1e-12, atol=1e-12)
    P = rng.normal(size=(200, 3))
    P /= np.linalg.norm(P, axis=1, keepdims=True)
    assert np.allclose(sm.stereo_inv(sm.stereo(P)), P, atol=1e-12)
    assert np.allclose(sm.stereo_inv(0), (0, 0, -1)) and np.allclose(sm.stereo_inv(np.inf), (0, 0, 1))
    assert sm.stereo((0, 0, -1)) == 0 and not np.isfinite(sm.stereo((0, 0, 1)))
    th = np.linspace(0, 2 * np.pi, 9)
    assert np.allclose(sm.stereo_inv(np.exp(1j * th))[:, 2], 0), "the unit circle is the equator"
    assert np.allclose(sm.stereo_inv(1j), (0, 1, 0)) and np.allclose(np.linalg.norm(sm.stereo_inv(z), axis=1), 1)


def test_stereo_inv_is_conformal():
    z = rng.normal(size=50) + 1j * rng.normal(size=50)
    h = 1e-6
    d1 = (sm.stereo_inv(z + h) - sm.stereo_inv(z - h)) / (2 * h)
    d2 = (sm.stereo_inv(z + 1j * h) - sm.stereo_inv(z - 1j * h)) / (2 * h)
    assert np.allclose((d1 * d2).sum(1), 0, atol=1e-7), "right angles stay right"
    scale = 2 / (1 + np.abs(z) ** 2)
    assert np.allclose(np.linalg.norm(d1, axis=1), scale, rtol=1e-6)
    assert np.allclose(np.linalg.norm(d2, axis=1), scale, rtol=1e-6), "the same stretch in every direction"


def test_lines_become_circles_through_N():
    for a, d in ((0.5 + 0.2j, 1 + 1j), (-2 + 0j, 1j), (0j, 1 + 0j)):
        P = sm.stereo_inv(a + d * np.linspace(-30, 30, 101))
        Q = np.vstack([P, [(0, 0, 1)]]) - P.mean(0)
        assert np.linalg.svd(Q, compute_uv=False)[-1] < 1e-9, "all in one plane with N: a circle through N"
    P = sm.stereo_inv(1.5 + 0.8 * np.exp(1j * np.linspace(0, 2 * np.pi, 60)))
    Q = np.vstack([P]) - P.mean(0)
    assert np.linalg.svd(Q, compute_uv=False)[-1] < 1e-9, "circles stay circles"


def test_unitary_mobius_maps_are_rotations():
    a, b = 0.6 * np.exp(0.4j), 0.8 * np.exp(-1.1j)
    M = np.array([[a, b], [-np.conj(b), np.conj(a)]])
    z = rng.normal(size=40) + 1j * rng.normal(size=40)
    P, Q = sm.stereo_inv(z), sm.stereo_inv(sm.mobius(M, z))
    R, *_ = np.linalg.lstsq(P, Q, rcond=None)
    assert np.allclose(P @ R, Q, atol=1e-10)
    assert np.allclose(R.T @ R, np.eye(3), atol=1e-10) and np.linalg.det(R) == pytest.approx(1.0)
    assert sm.mobius(M, np.inf) == pytest.approx(a / -np.conj(b))


@pytest.mark.parametrize("kind", ["elliptic", "hyperbolic", "loxodromic"])
def test_mobius_flows_are_one_parameter_groups(kind):
    P = sx.Plot(0, 0, 200, 200, (-2, 2), (-2, 2))
    fl = sm.MobiusFlow(P, a=-1 + 0.3j, b=1.2, kind=kind)
    z = rng.normal(size=20) + 1j * rng.normal(size=20)
    assert np.allclose(fl.map(z, 0.0), z)
    assert np.allclose(mob(fl.matrix(0.4) @ fl.matrix(0.9), z), fl.map(z, 1.3), atol=1e-9)
    assert np.allclose(fl.map(np.array([-1 + 0.3j, 1.2]), 2.0), [-1 + 0.3j, 1.2]), "fixed points stay"
    assert np.linalg.det(fl.matrix(0.5)) == pytest.approx(1.0)
    d0 = np.abs(z - 1.2)
    if kind == "elliptic":
        # circles of Apollonius: |z − a| / |z − b| is kept
        r0 = np.abs(z + 1 - 0.3j) / d0
        w = fl.map(z, 1.0)
        assert np.allclose(np.abs(w + 1 - 0.3j) / np.abs(w - 1.2), r0)
    else:
        w = fl.map(z, 6.0)
        assert np.median(np.abs(w - 1.2)) < 0.05 * np.median(d0), "streams into b"


def mob(M, z):
    return sm.mobius(M, z)


def test_lift_slides_along_the_projection_ray():
    R = sm.RiemannSphere(0, 0, 300, 200)
    z = rng.normal(size=30) * 2 + 1j * rng.normal(size=30) * 2
    N = np.array([0, 0, 1.0])
    p = np.stack([z.real, z.imag, np.zeros(30)], 1)
    for u in (0.0, 0.3, 0.7, 1.0):
        L = R.lifted(z, u)
        assert np.allclose(np.cross(L - N, p - N), 0, atol=1e-12), "on the line through N"
    assert np.allclose(R.lifted(z, 0.0), p) and np.allclose(R.lifted(z, 1.0), sm.stereo_inv(z))
    seq = sx.Sequence()
    seq.add(R)
    R.lift._now = 0.0
    seq.play(sm.LiftToSphere(R), R.turn(az=10, el=-20), duration=1)
    seq._update_values(1.0)
    assert R.lift() == 1.0 and R.az() == 10 and R.el() == -20


class _Fake:
    def queue(self, command, **params):
        pass


def _winding(img, c, r):
    """How many times the phase loop turns along a small circle of pixels (colours compared by direction, so the
    shading's brightness doesn't matter)."""
    lut = sm.theme.phase_lut(256).astype(float)
    lut /= np.linalg.norm(lut, axis=1, keepdims=True)
    th = np.linspace(0, 2 * np.pi, 361)[:-1]
    px = img[(c[1] + r * np.sin(th)).astype(int), (c[0] + r * np.cos(th)).astype(int), :3].astype(float)
    px /= np.linalg.norm(px, axis=1, keepdims=True)
    idx = np.argmax(px @ lut.T, 1)
    step = (np.diff(np.r_[idx, idx[0]]) + 128) % 256 - 128
    return step.sum() / 256


def test_z_squared_winds_twice_round_0_and_round_infinity(monkeypatch):
    monkeypatch.setattr(sx, "session", lambda: _Fake())
    for el in (-90, 90):
        R = sm.SphereMap(0, 0, 300, 300, lambda z: z**2, az=-90, el=el, net=False, res=2)
        R()
        pole = (0, 0, -1) if el < 0 else (0, 0, 1)
        X, Y, _ = R.S.proj(*[np.array([v], float) for v in pole])
        w = _winding(R.S.img, (X[0] * 2, Y[0] * 2), 18)
        assert abs(w) == pytest.approx(2, abs=0.02), (el, w)
        assert np.isfinite(R.S.zb[300, 300]) and not np.isfinite(R.S.zb[5, 5]), "the z-buffer: the disc only"


def test_opacity_fades_the_surface_and_mesh_edges_are_soft(monkeypatch):
    monkeypatch.setattr(sx, "session", lambda: _Fake())
    R = sm.SphereMap(0, 0, 200, 200, lambda z: z, net=False, res=1, opacity=40.0)
    R()
    assert R.S.img[..., 3].max() == int(255 * 0.4), "the alpha scaled"
    R.opacity._now = 0.0
    R()
    assert R.S.img[..., 3].max() == 0
    R.opacity._now = 100.0
    R.lift._now = 0.5
    R()
    a = R.S.img[..., 3]
    assert ((a > 0) & (a < 255)).sum() > 50, "a soft rim on the sheet between plane and sphere"
