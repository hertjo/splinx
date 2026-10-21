"""splinx.chem.orbitals: hydrogen-like orbitals (normalized, orthogonal, nodes, 90 % lobes) and Hückel π orbitals
(known energies in β, orthonormal coefficients, nodes, HOMO / LUMO, lobes)."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.chem.orbitals import _radial
from splinx.chem.surfaces import BOHR

DATA = os.path.join(os.path.dirname(__file__), "data")


def test_radial_functions_are_normalized_with_their_nodes():
    r = np.linspace(0, 90, 300001)
    for n, l in [(1, 0), (2, 0), (2, 1), (3, 0), (3, 1), (3, 2), (4, 3)]:
        R = _radial(n, l, 1.0, r)
        assert np.trapezoid((R * r) ** 2, r) == pytest.approx(1.0, abs=1e-6)
        inner = R[1:-1][np.abs(R[1:-1]) > 1e-12]
        assert int(np.sum(np.diff(np.sign(inner)) != 0)) == n - l - 1, (n, l)
        assert chem.orbital(n, l, 0).nodes() == (n - l - 1, l)


def test_orbitals_on_the_grid_are_orthonormal():
    a = chem.orbital("3d_xy", points=56)
    g = a.grid
    X, Y, Z = g.points()
    P = np.c_[X.ravel(), Y.ravel(), Z.ravel()]
    dV = np.prod(g.spacing) / BOHR**3
    names = ["3d_xy", "3d_x2-y2", "3d_z2", "3d_xz", "3p_z", "3s"]
    F = np.array([chem.orbital(nm, points=8)(P) for nm in names])
    S = F @ F.T * dV
    assert np.allclose(S, np.eye(len(names)), atol=0.02)
    assert chem.orbital("2p_x")(np.array([[1.0, 0, 0]]))[0] > 0, "p_x positive along +x"
    assert chem.orbital("2p_y")(np.array([[0, 1.0, 0]]))[0] > 0


def test_lobes_enclose_ninety_percent_with_the_right_shapes():
    for name, parts in [("2p_z", [-1, 1]), ("3d_xy", [-1, -1, 1, 1]), ("3d_z2", [-1, 1, 1]), ("1s", [1])]:
        o = chem.orbital(name)
        v = o.grid.values
        inside = np.abs(v) >= o.level
        assert (v[inside] ** 2).sum() / (v**2).sum() == pytest.approx(0.9, abs=0.01)
        s = o.surface()
        assert sorted(p.sign for p in s.parts) == parts, name
        assert all(p.mesh.is_watertight() for p in s.parts)
    s = chem.orbital("2p_z").surface()
    for p in s.parts:
        assert (np.sign(p.mesh.V[:, 2]) == p.sign).all()
    big = chem.orbital("2p_z", Z=1).surface().volume(1)
    assert chem.orbital("2p_z", Z=2).surface().volume(1) == pytest.approx(big / 8, rel=0.05), "Z shrinks it as 1/Z"


def test_orbital_names():
    assert (chem.orbital("3dxy").l, chem.orbital("3dxy").m) == (2, -2)
    assert chem.orbital("4f_xyz").m == -2
    with pytest.raises(ValueError):
        chem.orbital("2d_xy")
    with pytest.raises(ValueError):
        chem.orbital("2q")


def test_huckel_energies_in_beta():
    assert np.allclose(chem.huckel(chem.example("ethylene")).energies, [1, -1])
    gold = (1 + np.sqrt(5)) / 2
    assert np.allclose(chem.huckel(chem.example("butadiene")).energies, [gold, gold - 1, 1 - gold, -gold])
    h = chem.huckel(chem.example("benzene"))
    assert np.allclose(h.energies, [2, 1, 1, -1, -1, -2])
    assert h.electrons == 6 and h.homo.x == pytest.approx(1) and h.lumo.x == pytest.approx(-1)
    assert np.allclose(h.C.T @ h.C, np.eye(6)), "orthonormal coefficients"
    assert [mo.occupation for mo in h.mos] == [2, 2, 2, 0, 0, 0]
    assert h.homo.energy == "α + 1.000β"


def test_huckel_nodes():
    h = chem.huckel(chem.example("butadiene"))
    assert [mo.nodes for mo in h.mos] == [0, 1, 2, 3]
    b = chem.huckel(chem.example("benzene"))
    assert [mo.nodes for mo in b.mos] == [0, 2, 2, 4, 4, 6], "sign changes round the ring: twice the nodal planes"


def test_diels_alder_partners():
    cp = chem.huckel(chem.molecule(os.path.join(DATA, "cyclopentadiene.sdf")))
    assert cp.electrons == 4 and len(cp.atoms) == 4
    t = sorted(cp.atoms, key=lambda a: -abs(cp.homo.coefficient(a)))[:2]  # the termini
    assert cp.homo.coefficient(t[0]) * cp.homo.coefficient(t[1]) < 0, "the diene's HOMO: termini opposite"
    ma = chem.huckel(chem.molecule(os.path.join(DATA, "maleic-anhydride.sdf")))
    assert len(ma.atoms) == 7 and ma.kinds.count("C") == 4
    assert ma.electrons == 8 and ma.kinds.count("O:") == 1 and ma.kinds.count("O=") == 2
    lumo = ma.lumo
    assert lumo.occupation == 0 and lumo.x < ma.homo.x
    assert np.allclose(ma.C.T @ ma.C, np.eye(7))
    ring_o = ma.atoms[ma.kinds.index("O:")]
    assert abs(lumo.coefficient(ring_o)) < 1e-6
    alkene = [a for a in ma.atoms if ma.molecule.elements[a] == "C" and
              not any(ma.molecule.elements[j] == "O" for b in ma.molecule.bonds.tolist() if a in b for j in b)]
    assert len(alkene) == 2 and lumo.coefficient(alkene[0]) * lumo.coefficient(alkene[1]) < 0, "π*: C=C opposite"


def test_mo_lobes_on_both_faces():
    h = chem.huckel(chem.example("ethylene"))
    s = h.mos[0].surface()
    assert sorted(p.sign for p in s.parts) == [-1, 1]
    n = h.normals[0]
    c = h.molecule.coords[h.atoms].mean(0)
    for p in s.parts:
        side = np.sign((p.mesh.V - c) @ n)
        assert (side == p.sign).mean() > 0.95, "π bonding: + on one face, − on the other"
    s2 = h.mos[1].surface()
    assert len(s2.parts) == 4, "π*: a node between the carbons"
    f = h.mos[0].flipped()
    assert np.allclose(f.coefficients, -h.mos[0].coefficients)
