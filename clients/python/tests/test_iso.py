"""splinx.three.iso: marching tetrahedra on a sampled field — areas and volumes of known shapes, closed and
consistently oriented meshes, field normals, decimation, pieces, and speed."""
import time

import numpy as np
import pytest

from splinx import draw as sx
from splinx.three.iso import Grid, Mesh, isosurface


def _sphere(spacing=0.1, r=1.0):
    g = Grid.of(lambda X, Y, Z: np.sqrt(X**2 + Y**2 + Z**2), (-1.5,) * 3, (1.5,) * 3, spacing)
    return g, g.isosurface(r, inside="below")


def test_sphere_area_volume_and_closed():
    _, m = _sphere(0.1)
    assert m.area() == pytest.approx(4 * np.pi, rel=0.01)
    assert m.volume() == pytest.approx(4 / 3 * np.pi, rel=0.01)
    assert m.is_watertight()
    r = np.linalg.norm(m.V, axis=1)
    assert np.abs(r - 1).max() < 0.01, "smoothed vertices are put back on the level"
    assert np.allclose(np.einsum("ij,ij->i", m.N, m.V / r[:, None]), 1, atol=1e-3), "normals point outward"


def test_torus_area_and_volume():
    R, r = 1.0, 0.35
    g = Grid.of(lambda X, Y, Z: (np.sqrt(X**2 + Y**2) - R) ** 2 + Z**2, (-1.5, -1.5, -0.5), (1.5, 1.5, 0.5), 0.05)
    m = g.isosurface(r * r, inside="below")
    assert m.area() == pytest.approx(4 * np.pi**2 * R * r, rel=0.01)
    assert m.volume() == pytest.approx(2 * np.pi**2 * R * r * r, rel=0.015)
    assert m.is_watertight()
    assert (m.components() == 0).all(), "one piece"


def test_density_inside_above_and_raw_mesh_closed():
    a = np.linspace(-2, 2, 33)
    X, Y, Z = np.meshgrid(a, a, a, indexing="ij")
    rho = np.exp(-(X**2 + Y**2 + Z**2))
    m = isosurface(rho, np.exp(-1.0), origin=(-2, -2, -2), spacing=a[1] - a[0], smooth=0)
    assert m.is_watertight() and m.volume() == pytest.approx(4 / 3 * np.pi, rel=0.03)


def test_cut_by_the_grid_edge_still_closes():
    g = Grid.of(lambda X, Y, Z: np.sqrt(X**2 + Y**2 + Z**2), (0, -1.5, -1.5), (1.5, 1.5, 1.5), 0.1)
    m = g.isosurface(1.0, inside="below")
    assert m.is_watertight()
    assert m.volume() == pytest.approx(2 / 3 * np.pi, rel=0.02), "half a ball, closed where the grid ends"


def test_two_blobs_are_two_pieces_largest_first():
    f = lambda X, Y, Z: np.minimum(np.sqrt((X + 1.2) ** 2 + Y**2 + Z**2) / 0.8,  # noqa: E731
                                   np.sqrt((X - 1.2) ** 2 + Y**2 + Z**2) / 0.5)
    m = Grid.of(f, (-2.5, -1.2, -1.2), (2.5, 1.2, 1.2), 0.08).isosurface(1.0, inside="below")
    c = m.components()
    assert set(c.tolist()) == {0, 1}
    assert (c == 0).sum() > (c == 1).sum()
    big = m.subset(c == 0)
    assert big.is_watertight() and big.V[:, 0].mean() < 0


def test_decimate_to_a_target():
    _, m = _sphere(0.05)
    assert len(m) > 20000
    d = m.decimate(2000)
    assert 1500 <= len(d) <= 2000
    assert d.area() == pytest.approx(4 * np.pi, rel=0.03)
    assert d.volume() == pytest.approx(4 / 3 * np.pi, rel=0.03)
    assert d.decimate(5000) is d


def test_grid_interpolates_linear_fields_exactly():
    g = Grid.of(lambda X, Y, Z: 2 * X - Y + 0.5 * Z, (-1, -1, -1), (1, 2, 1), 0.25)
    P = np.random.default_rng(0).uniform(-0.9, 0.9, (50, 3))
    assert np.allclose(g(P), 2 * P[:, 0] - P[:, 1] + 0.5 * P[:, 2])
    assert np.allclose(g.gradient(P), [2, -1, 0.5])
    h = Grid.around([[0, 0, 0], [1, 0, 0]], lambda X, Y, Z: X, pad=2.0, spacing=0.5)
    assert np.allclose(h.origin, [-2, -2, -2]) and h.shape == (11, 9, 9)


def test_transformed_and_empty():
    _, m = _sphere(0.15)
    t = m.transformed(np.diag([1.0, -1.0, -1.0]), (5, 0, 0), 2.0)
    assert t.volume() == pytest.approx(8 * m.volume()) and np.allclose(t.V.mean(0), [5, 0, 0], atol=0.05)
    e = Grid.of(lambda X, Y, Z: X * 0, (0, 0, 0), (1, 1, 1), 0.5).isosurface(1.0)
    assert len(e) == 0 and e.area() == 0.0 and not e.is_watertight()
    assert isinstance(e, Mesh) and sx.isosurface is isosurface


def test_fast_enough():
    g = Grid.of(lambda X, Y, Z: np.sqrt(X**2 + Y**2 + Z**2), (-1.5,) * 3, (1.5,) * 3, 0.05)  # 61³
    g.isosurface(1.0, inside="below")
    t = time.perf_counter()
    m = g.isosurface(1.0, inside="below")
    dt = time.perf_counter() - t
    assert len(m) > 40000 and dt < 1.0, f"{dt:.3f} s"
