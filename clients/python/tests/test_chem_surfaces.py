"""splinx.chem.surfaces: van der Waals / solvent-accessible / promolecular-density surfaces and Gaussian .cube
files (read, written, their ± isosurfaces)."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.chem.surfaces import BOHR, _atom_density, _slater_shells

DATA = os.path.join(os.path.dirname(__file__), "data")


def _hard_union_volume(m, extra=0.0, n=300_000):
    R = np.array([chem.ELEMENTS[e][1] for e in m.elements]) + extra
    lo, hi = m.coords.min(0) - R.max(), m.coords.max(0) + R.max()
    X = np.random.default_rng(0).uniform(lo, hi, (n, 3))
    inside = np.zeros(n, bool)
    for p, r in zip(m.coords, R):
        inside |= ((X - p) ** 2).sum(1) < r * r
    return inside.mean() * np.prod(hi - lo)


def test_a_lone_atom_is_its_van_der_waals_sphere():
    s = chem.surface(chem.Molecule(["C"], [[1.0, 2.0, 3.0]]), "vdw")
    assert len(s.parts) == 1 and s.parts[0].sign == 0 and s.mesh.is_watertight()
    r = np.linalg.norm(s.mesh.V - [1, 2, 3], axis=1)
    assert np.abs(r - 1.70).max() < 0.03


def test_vdw_is_a_smooth_union_and_sas_is_larger():
    m = chem.example("benzene")
    vdw, sas = chem.surface(m, "vdw"), chem.surface(m, "sas", probe=1.4)
    union = _hard_union_volume(m)
    assert union < vdw.volume() < 1.1 * union, "the crevices filled smoothly, little more"
    assert sas.volume() == pytest.approx(_hard_union_volume(m, 1.4), rel=0.08)
    assert vdw.mesh.is_watertight() and len(vdw.parts) == 1
    n = vdw.mesh.N
    assert np.allclose(np.linalg.norm(n, axis=1), 1)


def test_slater_densities():
    r = np.array([0.3, 1.0, 2.5])
    assert np.allclose(_atom_density(1)(r), np.exp(-2 * r) / np.pi), "hydrogen's 1s exactly"
    assert _slater_shells(6) == [(1.0, pytest.approx(5.7), 2), (2.0, pytest.approx(1.625), 4)]
    # ∫ρ = Z
    rr = np.linspace(1e-4, 30, 20001)
    for z in (1, 6, 8, 16):
        assert np.trapezoid(4 * np.pi * rr**2 * _atom_density(z)(rr), rr) == pytest.approx(z, rel=1e-3)


def test_density_surface_of_hydrogen():
    s = chem.surface(chem.Molecule(["H"], [[0, 0, 0]]), "density", level=0.002)
    r = np.linalg.norm(s.mesh.V, axis=1)
    want = -np.log(0.002 * np.pi) / 2 * BOHR  # ρ = e^(−2r) / π
    assert np.abs(r - want).max() < 0.03
    caffeine = chem.surface(chem.example("caffeine"), "density")
    assert len(caffeine.parts) == 1 and caffeine.mesh.is_watertight()


def test_cube_file_reads_as_the_orbital_it_holds():
    v = chem.cube(os.path.join(DATA, "h-2pz.cube"))
    assert v.molecule.elements == ["H"] and np.allclose(v.molecule.coords, 0)
    assert np.allclose(v.grid.origin, -9 * BOHR) and np.allclose(v.grid.spacing, 1.5 * BOHR)
    X, Y, Z = (a / BOHR for a in v.grid.points())
    psi = Z * np.exp(-np.sqrt(X**2 + Y**2 + Z**2) / 2) / (4 * np.sqrt(2 * np.pi))
    assert np.abs(v.values - psi).max() < 1e-6
    lev = v.enclosing(0.9)
    s = v.isosurface(lev)
    assert s.kind == "orbital" and sorted(p.sign for p in s.parts) == [-1, 1]
    for p in s.parts:
        assert p.mesh.is_watertight()
        assert (np.sign(p.mesh.V[:, 2]) == p.sign).all(), "+ lobe above the nodal plane, − below"
    assert s.volume(1) == pytest.approx(s.volume(-1), rel=1e-6)


def test_write_cube_round_trip(tmp_path):
    m = chem.example("water")
    g = chem.density(m, spacing=0.4, pad=2.0)
    p = chem.write_cube(str(tmp_path / "w.cube"), g, m)
    v = chem.cube(p)
    assert v.values.shape == g.shape and np.allclose(v.values, g.values, rtol=1e-4, atol=1e-9)
    assert np.allclose(v.grid.origin, g.origin, atol=1e-5) and v.molecule.elements == m.elements
    assert np.allclose(v.molecule.coords, m.coords, atol=1e-5)
    s = v.isosurface(0.002)
    assert s.kind == "cube" and len(s.parts) == 1


def test_errors(tmp_path):
    with pytest.raises(ValueError, match="kind"):
        chem.surface(chem.example("water"), "blobby")
    bad = tmp_path / "skew.cube"
    bad.write_text("a\nb\n    0 0 0 0\n    2 1 0.5 0\n    2 0 1 0\n    2 0 0 1\n" + " 0" * 8 + "\n")
    with pytest.raises(ValueError, match="skewed"):
        chem.cube(str(bad))
