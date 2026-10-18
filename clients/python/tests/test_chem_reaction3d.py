"""splinx.chem.reaction3d: reactants moving atom for atom into the product in 3D (the Diels-Alder endo approach,
bonds forming and double bonds shifting)."""
import os

import numpy as np
import pytest

from splinx import chem

DATA = os.path.join(os.path.dirname(__file__), "data")


def _da():
    cpd, ma, endo = (chem.read_sdf(os.path.join(DATA, f)) for f in
                     ("cyclopentadiene.sdf", "maleic-anhydride.sdf", "endo-adduct.sdf"))
    return chem.reaction3d(chem.reaction([cpd, ma], [endo]))


def _inter(r, P):
    A, B = P[r.group == 0], P[r.group == 1]
    return float(np.min(np.linalg.norm(A[:, None] - B[None], axis=2)))


def test_diels_alder_ends_on_the_product_and_starts_apart():
    r = _da()
    endo = r.products[0]
    P1 = r.positions(1.0)
    assert len(r) == len(endo) and r.elements == endo.elements
    # exactly the product's geometry (centred): every distance the conformer's
    D = lambda X: np.linalg.norm(X[:, None] - X[None], axis=2)  # noqa: E731
    assert np.allclose(D(P1), D(endo.coords), atol=1e-9)
    assert np.allclose(r.positions(r.done), P1)
    assert _inter(r, r.positions(0.0)) > 6.0, "the two reactants start well apart"
    # they come together steadily, and at u = meet the forming bonds are about a transition state's length
    gaps = [_inter(r, r.positions(u)) for u in np.linspace(0, r.meet, 8)]
    assert all(a >= b - 1e-9 for a, b in zip(gaps, gaps[1:]))
    L = [np.linalg.norm(r.positions(r.meet)[a] - r.positions(r.meet)[b]) for a, b in r.formed]
    assert all(2.1 < x < 2.8 for x in L) and abs(L[0] - L[1]) < 0.1, "both σ bonds form together"


def test_diels_alder_bonds_two_sigma_formed_and_the_double_bond_moves():
    r = _da()
    ch = {(a, b): (x, y) for a, b, x, y in r.changes}
    # the product's numbering: C3, C4 the diene's ends, C5, C6 the dienophile's carbons, C8=C9 the new C=C
    assert ch[(3, 5)] == (0, 1) and ch[(4, 6)] == (0, 1), "two new C–C σ bonds"
    assert ch[(3, 8)] == (2, 1) and ch[(4, 9)] == (2, 1) and ch[(8, 9)] == (1, 2), "the diene's C=C shift"
    assert ch[(5, 6)] == (2, 1), "the dienophile's C=C becomes single"
    assert len(ch) == 6
    k = {tuple(p): i for i, p in enumerate(r.pairs.tolist())}
    o = r.orders(0.0)
    assert o[k[(3, 5)]] == 0 and o[k[(8, 9)]] == 1
    a, b, rad, _ = r.sticks(0.0)
    assert not any({int(x), int(y)} in ({3, 5}, {4, 6}) for x, y in zip(a, b)), "no stick before it forms"
    m = r.orders(0.5 * (r.meet + r.done))
    assert 0 < m[k[(3, 5)]] < 1 and 1 < m[k[(8, 9)]] < 2, "half way: partial bonds"
    assert np.allclose(r.orders(1.0), r.o1)


def test_diels_alder_approach_is_endo():
    r = _da()
    P = r.positions(r.meet)
    # endo: the anhydride's carbonyl carbons (10, 11) under the diene's middle (C8, C9), away from its CH2 (7)
    for c in (10, 11):
        assert np.linalg.norm(P[c] - P[[8, 9]].mean(0)) < np.linalg.norm(P[c] - P[7]) - 0.4
    # the dienophile approaches face on: the diene's plane and the dienophile's C=C plane nearly parallel
    def normal(idx):
        X = P[idx] - P[idx].mean(0)
        return np.linalg.svd(X)[2][-1]
    n1 = normal([3, 4, 7, 8, 9])
    n2 = normal([5, 6, 10, 11, 0])
    assert abs(n1 @ n2) > 0.8


def test_rigid_reactants_keep_their_shape_on_the_way_in():
    r = _da()
    cpd = r.reactants[0]
    D = lambda X: np.linalg.norm(X[:, None] - X[None], axis=2)  # noqa: E731
    sel = r.group == 0
    order = np.argsort(r.reactant[sel])
    for u in (0.0, 0.2, r.meet):
        X = r.positions(u)[sel][order]
        assert np.allclose(D(X), D(cpd.coords), atol=1e-6)


def test_a_reaction_of_bundled_molecules_and_its_molecule_at_u():
    r = chem.reaction3d([chem.example("butadiene"), chem.example("ethylene")], [chem.example("cyclohexene")])
    assert len(r.formed) == 2
    m0, m1 = r.molecule_at(0.0), r.molecule_at(1.0)
    assert len(m0.bonds) == len(m1.bonds) - 2
    assert sorted(m1.orders.tolist()) == sorted(r.products[0].orders.tolist())
    assert np.allclose(r.atom_radii(0.3), r.radii)
    with pytest.raises(ValueError):
        chem.reaction3d(chem.reaction("butadiene + ethylene -> cyclohexene"), meet=0.9, done=0.5)
    with pytest.raises(TypeError):
        chem.reaction3d(chem.example("water"))
