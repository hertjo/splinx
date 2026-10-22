"""Folding: the Cα structure-based (Gō) model, its forces, Langevin runs from a coil to the native state, observables
and the cache."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.chem import folding

DATA = os.path.join(os.path.dirname(__file__), "data")
TRPCAGE = os.path.join(DATA, "1l2y.pdb.gz")
PGB1 = os.path.join(DATA, "1pga.cif.gz")


@pytest.fixture(scope="module")
def trp():
    return chem.protein(TRPCAGE)


@pytest.fixture(scope="module")
def run(trp, tmp_path_factory):
    os.environ["SPLINX_CHEM_CACHE"] = str(tmp_path_factory.mktemp("fold-cache"))
    try:
        return chem.fold(trp, frames=120, steps=40000, replicas=6, seed=3)
    finally:
        del os.environ["SPLINX_CHEM_CACHE"]


def test_native_is_the_minimum_and_forces_match_the_energy(trp):
    m = folding.go_model(trp)
    assert len(m.contacts) >= 15 and (np.diff(m.contacts, axis=1) >= 4).all()
    F0, E0 = m.forces(trp.ca[None])
    assert abs(E0[0] + len(m.contacts)) < 0.05 and np.abs(F0).max() < 0.05  # every well at its bottom
    rng = np.random.default_rng(0)
    X = (trp.ca + rng.normal(scale=0.6, size=trp.ca.shape))[None]
    F, _ = m.forces(X)
    h, num = 1e-6, np.zeros_like(X)
    for i in range(X.shape[1]):
        for k in range(3):
            Xp, Xm = X.copy(), X.copy()
            Xp[0, i, k] += h
            Xm[0, i, k] -= h
            num[0, i, k] = -(m.forces(Xp)[1] - m.forces(Xm)[1])[0] / (2 * h)
    assert np.abs(num - F).max() < 1e-4 * max(np.abs(F).max(), 1.0)
    # the coil's forces: no native wells, every pair repels
    Fc, Ec = m.forces(trp.ca[None], attract=False)
    assert Ec[0] > E0[0]


def test_trp_cage_folds_from_a_coil(run, trp):
    f = run
    assert len(f) == 120 and f.ca.shape == (120, 20, 3)
    assert f.q[0] < 0.6 and f.rmsd[0] > 3.0  # a coil
    assert f.q[-10:].mean() > 0.85 and f.rmsd[-10:].mean() < 2.0  # the native state
    assert 0 < f.folded < len(f) and f.q[f.folded:].min() > 0.6
    assert f.energy[-10:].mean() < f.energy[:5].mean()
    assert np.all(np.diff(f.time) > 0) and f.formed.shape == (120, len(f.contacts))
    assert np.allclose(f.q, f.formed.mean(1))
    # aligned onto the native at the end, and no rotation jumps on the way
    assert np.sqrt(((f.ca[-1] - f.native) ** 2).sum(1).mean()) < 2.0
    step = np.linalg.norm(np.diff(f.ca, axis=0), axis=2).max(1)
    assert step.max() < 12.0
    assert f.rg[0] > f.rg[-1] - 1.0
    # the helix (residues 2-9) is there at the end
    assert (f.ss[-1][2:8] == "H").all() and (f.native_ss[2:8] == "H").all()


def test_reproducible_and_cached(run, trp, tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_CHEM_CACHE", str(tmp_path))
    a = chem.fold(trp, frames=40, steps=6000, replicas=2, seed=5)
    files = os.listdir(tmp_path / "fold")
    assert len(files) == 1 and files[0].endswith(".npz")
    monkeypatch.setattr(folding, "_Run", lambda *a, **k: (_ for _ in ()).throw(AssertionError("ran again")))
    b = chem.fold(trp, frames=40, steps=6000, replicas=2, seed=5)  # from the cache
    assert np.allclose(a.ca, b.ca) and np.allclose(a.energy, b.energy) and a.folded == b.folded
    monkeypatch.undo()
    monkeypatch.setenv("SPLINX_CHEM_CACHE", str(tmp_path))
    c = chem.fold(trp, frames=40, steps=6000, replicas=2, seed=5, cache=False)
    assert np.allclose(a.ca, c.ca)  # the same seed, the same run
    d = chem.fold(trp, frames=40, steps=6000, replicas=2, seed=6, cache=False)
    assert not np.allclose(a.ca, d.ca)


def test_ca_secondary_structure():
    p = chem.protein(PGB1)
    ss = folding.ca_ss(p.ca)
    # protein G B1: β1 2-8, β2 13-19, α 23-36, β3 42-46, β4 51-55 (records, 1-based); from the Cα trace alone
    assert (ss[24:35] == "H").all()
    assert (ss[2:7] == "E").all() and (ss[42:46] == "E").all() and (ss[51:54] == "E").all()
    assert not (ss[:20] == "H").any()
    # a straight chain has no partner strand: coil
    X = np.c_[np.arange(10) * 3.8, np.zeros(10), np.zeros(10)] + np.c_[np.zeros(10), np.r_[[0, 0.5] * 5], np.zeros(10)]
    assert (folding.ca_ss(X) == "C").all()


def test_hysteresis_removes_flicker():
    raw = np.array([list("CCCC"), list("HCCC"), list("CCCC"), list("HHCC"), list("HHCC"), list("HHCC"),
                    list("HCCC"), list("HHCC")])
    out = folding._hysteresis(raw, on=3, off=3)
    assert (out[:5, 0] == "C").all() and (out[5:, 0] == "H").all()
    assert (out[:, 2] == "C").all()


def test_errors(trp):
    with pytest.raises(ValueError, match="chain"):
        chem.fold(trp, chain="Z")
