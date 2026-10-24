"""splinx.chem.md: an all-atom MD trajectory (DCD / XTC with a topology) as a Folding: alignment, Q (heavy-atom
native contacts), RMSD, Rg, DSSP from the real backbone per frame, real backbone H-bonds, the cache, and the
folding visuals (cartoon on the carbonyls, side chains as sticks, panels, clock). Data: Trp-cage (1L2Y, NMR model
1 with hydrogens) moved rigidly, jittered and pulled apart, written by our own writers."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.anim.morphs import capture
from splinx.chem import mdfiles
from splinx.chem.folding import _kabsch

DATA = os.path.join(os.path.dirname(__file__), "data")
TRPCAGE = os.path.join(DATA, "1l2y.pdb.gz")


def _rot(a, b):
    ca, sa, cb, sb = np.cos(a), np.sin(a), np.cos(b), np.sin(b)
    return np.array([[ca, -sa, 0], [sa, ca, 0], [0, 0, 1]]) @ np.array([[1, 0, 0], [0, cb, -sb], [0, sb, cb]])


@pytest.fixture(scope="module")
def data(tmp_path_factory):
    """(protein, frames (F, n, 3), dcd path, xtc path): 12 native frames turned and moved with 0.1 Å of jitter,
    then 8 with residues 11–20 pulled away from the helix (the cage opened)."""
    d = tmp_path_factory.mktemp("md")
    os.environ["SPLINX_CHEM_CACHE"] = str(d / "cache")
    p = chem.protein(TRPCAGE)
    rng = np.random.default_rng(4)
    X0 = p.coords
    frames = []
    for k in range(20):
        Y = X0.copy()
        if k >= 12:  # the C-terminal half moved off by up to 12 Å
            far = p.atom_res >= 10
            Y[far] += np.array([1.0, 0.5, 0.2]) * (k - 11) * 1.5
        Y = (Y - Y.mean(0)) @ _rot(0.3 * k, 0.2 * k).T + [k, -2 * k, 5]
        frames.append(Y + rng.normal(size=Y.shape) * 0.1)
    X = np.array(frames, np.float32)
    dcd, xtc = d / "trp.dcd", d / "trp.xtc"
    mdfiles.write_dcd(dcd, X, timestep=0.002, nsavc=5000)  # a frame every 10 ps
    mdfiles.write_xtc(xtc, X, timestep=10.0)
    yield p, X, str(dcd), str(xtc)
    del os.environ["SPLINX_CHEM_CACHE"]


def test_md_observables(data):
    p, X, dcd, xtc = data
    m = chem.md(TRPCAGE, dcd)
    assert isinstance(m, chem.Folding) and len(m) == 20 and m.ca.shape == (20, 20, 3)
    assert m.time_unit == "ns" and np.allclose(np.diff(m.time), 0.01, rtol=1e-4)
    # the native frames: aligned back onto the reference, Q near 1, RMSD about the jitter
    assert np.abs(m.ca[:12] - p.ca).max() < 0.6
    assert (m.q[:12] > 0.95).all() and (m.rmsd[:12] < 0.3).all()
    assert m.q[19] < 0.5 and m.rmsd[19] > 4 and m.rg[19] > m.rg[0] + 2
    assert np.all(np.diff(m.q[11:]) <= 0.02)  # pulling apart only breaks contacts
    # residue contacts: the ones between the halves break, the ones within each half stay
    across = (m.contacts[:, 0] < 10) & (m.contacts[:, 1] >= 10)
    assert across.any() and (~across).any()
    assert m.formed[:12].all() and not m.formed[19, across].any() and m.formed[19, ~across].all()
    # secondary structure: DSSP from the backbone (the native's in the native frames), held for `steady` frames
    assert "".join(m.native_ss).count("H") >= 6
    assert (m.ss[:12] == m.native_ss).mean() > 0.95
    # backbone H-bonds: the reference's, made in the native frames, the cross-half ones broken at the end
    hb = m.hbonds()
    assert len(hb) >= 5 and hb.formed[:12].mean() > 0.95 and set(hb.kind) <= {"H", "E", "T"}
    cross = (hb.pairs[:, 0] < 10) & (hb.pairs[:, 1] >= 10)
    if cross.any():
        assert not hb.formed[19, cross].any()
    # the same from the XTC (0.01 Å precision)
    mx = chem.md(TRPCAGE, xtc)
    assert np.abs(mx.q - m.q).max() < 0.02 and np.abs(mx.rmsd - m.rmsd).max() < 0.02
    assert (mx.ss == m.ss).mean() > 0.97


def test_md_atoms_are_aligned_and_lazy(data):
    p, X, dcd, _ = data
    m = chem.md(TRPCAGE, dcd, stride=2, start=1)
    assert len(m) == 10 and list(m.frame_index[:3]) == [1, 3, 5]
    A = m.atoms([0, 4], "name CA")
    assert A.shape == (2, 20, 3) and np.allclose(A, m.ca[[0, 4]], atol=1e-4)
    allat = m.atoms([2])
    moved, rmsd = _kabsch(allat[0], p.coords)
    assert rmsd < 0.3 and np.abs(allat[0] - p.coords).max() < 0.8  # already on the reference
    assert m.atoms(None, "sidechain").shape[:2] == (10, len(p.select("sidechain")))


def test_md_reference_alignment_and_options(data, tmp_path):
    p, X, dcd, _ = data
    first = chem.md(TRPCAGE, dcd, reference="first")
    assert first.q[0] > 0.99 and first.rmsd[0] < 1e-3
    ref_file = chem.md(TRPCAGE, dcd, reference=TRPCAGE, onto="reference")
    top = chem.md(TRPCAGE, dcd)
    assert np.allclose(ref_file.q, top.q) and np.allclose(ref_file.rmsd, top.rmsd)
    bb = chem.md(TRPCAGE, dcd, align="backbone", onto="first")
    assert np.allclose(bb.rmsd, top.rmsd)  # the RMSD is its own superposition
    assert np.abs(bb.ca[:12] - bb.ca[0]).max() < 0.6
    e = np.linspace(0, -50, 20)
    given = chem.md(TRPCAGE, dcd, energy=e)
    assert np.allclose(given.energy, e) and given.energy_unit == ""
    assert top.energy_unit == "kT" and top.energy.min() == 0
    with pytest.raises(ValueError, match="one value per frame"):
        chem.md(TRPCAGE, dcd, energy=[1, 2])
    with pytest.raises(ValueError, match="304 atoms, the trajectory 20"):
        bad = tmp_path / "bad.dcd"
        mdfiles.write_dcd(bad, X[:, :20])
        chem.md(TRPCAGE, str(bad))
    with pytest.raises(ValueError, match="onto"):
        chem.md(TRPCAGE, dcd, onto="frame")


def test_md_cache(data, monkeypatch, tmp_path):
    p, X, dcd, _ = data
    monkeypatch.setenv("SPLINX_CHEM_CACHE", str(tmp_path))
    a = chem.md(TRPCAGE, dcd)
    files = os.listdir(os.path.join(str(tmp_path), "md"))
    assert len(files) == 1 and files[0].endswith(".npz")
    called = []
    monkeypatch.setattr(chem.MD, "_compute", lambda *a, **k: called.append(1))
    b = chem.md(TRPCAGE, dcd)
    assert not called and np.array_equal(a.q, b.q) and np.array_equal(a.ss, b.ss)
    assert np.array_equal(a.hbonds().formed, b.hbonds().formed)


def test_md_ca_only_topology(data, tmp_path):
    p, X, dcd, _ = data
    ca = p.select("name CA")
    lines = [f"ATOM  {k + 1:5d}  CA  {p.resn[i]:>3s} A{p.resi[i]:4d}    {p.coords[i, 0]:8.3f}{p.coords[i, 1]:8.3f}"
             f"{p.coords[i, 2]:8.3f}  1.00  0.00           C" for k, i in enumerate(ca.tolist())]
    top = tmp_path / "ca.pdb"
    top.write_text("\n".join(lines) + "\nEND\n")
    # a Cα-only file has no backbone: the residues aren't polymer residues, so it says so
    t = tmp_path / "ca.dcd"
    mdfiles.write_dcd(t, X[:, ca])
    with pytest.raises(ValueError, match="no polymer residues"):
        chem.md(str(top), str(t))


def test_md_in_a_world_with_side_chains(data):
    p, X, dcd, _ = data
    m = chem.md(TRPCAGE, dcd)
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(m, hbonds=True, contacts=True, glow=True, ghost=0.5, lockin=True, sticks=True)
    assert isinstance(it, chem.FoldItem) and it.md_atoms is not None
    n_side = sum(1 for r in range(20) if len([i for i in range(p.res_atoms[r].start, p.res_atoms[r].stop)
                                               if p.elements[i] != "H" and p.names[i] not in ("N", "C", "O", "OXT")])
                 >= 2)
    assert len(it.md_atoms.items) == n_side and all(x in w.items for x in it.md_atoms.items)
    # each side chain starts at its residue's Cα, where the cartoon passes, frame by frame
    ca_rows = [list(top_idx).index(p._bb["CA"][r]) for r, top_idx in
               zip([p.atom_res[a[0]] for a in it.md_atoms.atoms], it.md_atoms.atoms)]
    for u in (0.0, 0.5, 1.0):
        it.show(u)
        for k, x in enumerate(it.md_atoms.items[:5]):
            r = p.atom_res[it.md_atoms.atoms[k][0]]
            assert np.allclose(x.coords[ca_rows[k]], it.chain.ca[r], atol=1e-6)
    # the cartoon's guides come from the carbonyls (not the Cα trace's)
    G = m.ribbon_guides(1.0)
    assert np.allclose(it.guides, G) and G.shape == (20, 20, 3)
    eye = chem.Eye(tuple(m.native.mean(0)), -90, 10, 14.0)
    it.show(0.3)
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert len(d.items) > 20
    with pytest.raises(ValueError, match="all-atom"):
        f = chem.fold(TRPCAGE, frames=20, steps=4000, replicas=2, seed=1)
        chem.World().add(f, sticks=True)


def test_md_with_the_folding_panels(data, monkeypatch):
    p, X, dcd, _ = data
    m = chem.md(TRPCAGE, dcd)
    clock = chem.FoldClock(m, duration=6.0)
    assert 0 <= clock.frame(3.0) <= len(m) - 1
    chem.fold_transition(m)
    fun = chem.FoldFunnel(m, grid=16)
    assert np.isfinite(fun.E[fun.support > 0.5]).all()
    assert len(m.settled()) == 20 and m.burial().shape == (20, 20)

    def panels():
        chem.fold_series(m, "q", 0, 0, 200, 60, 5)
        chem.fold_series(m, "energy", 0, 80, 200, 60, 5)
        chem.contact_map(m, 0, 160, 100, 5, flash=True)
        chem.fold_landscape(m, 120, 160, 100, 100, 5)
        chem.nucleus_strip(m, 0, 300, 200)
        fun.draw(0, 320, 200, 160, 5)

    from splinx.chem import foldplots
    said = []
    real = foldplots._text
    monkeypatch.setattr(foldplots, "_text", lambda s, *a, **k: (said.append(str(s)), real(s, *a, **k))[1])
    d = capture(panels)
    assert len(d.items) > 50
    texts = " | ".join(said)
    assert "free energy" in texts and "free energy vs Q" in texts and " ns" in texts and "kT" in texts


def test_md_makes_molecules_whole_across_the_box(data, tmp_path):
    p, X, dcd, _ = data
    L = 30.0  # a box smaller than the opened cage: atoms wrapped into it split the chain
    W = np.mod(X - X[:, :1] + L / 2, L)
    cells = np.tile([L, L, L, 90.0, 90.0, 90.0], (len(X), 1))
    wrapped = tmp_path / "wrapped.dcd"
    mdfiles.write_dcd(wrapped, W, cells=cells)
    a, b = chem.md(TRPCAGE, dcd), chem.md(TRPCAGE, str(wrapped))
    assert np.allclose(a.q, b.q, atol=1e-4) and np.allclose(a.rmsd, b.rmsd, atol=1e-3)
    assert (a.ss == b.ss).all()
    side_a, side_b = a.atoms([3, 19], "sidechain"), b.atoms([3, 19], "sidechain")
    assert np.allclose(side_a, side_b, atol=1e-3)
    off = chem.md(TRPCAGE, str(wrapped), unwrap=False, cache=False)
    assert off.rmsd[19] > b.rmsd[19] + 1  # left split, the chain is torn
    # a triclinic box: the box vectors from a, b, c, α, β, γ, and unwrapping by them
    B = mdfiles.box_vectors([40.0, 42.0, 44.0, 70.0, 80.0, 60.0])
    assert np.allclose(np.linalg.norm(B, axis=1), [40, 42, 44])
    assert np.isclose(np.degrees(np.arccos(B[0] @ B[1] / 40 / 42)), 60)
    chain = np.cumsum(np.full((50, 3), 1.2), axis=0)
    shifted = chain + np.where(np.arange(50)[:, None] > 25, B[1] - 2 * B[2], 0)
    assert np.allclose(mdfiles.unwrap(shifted, B), chain)


def test_gro_box_makes_the_topology_whole(tmp_path):
    p = chem.protein(TRPCAGE)
    L = 25.0
    X = np.mod(p.coords - p.coords[0] + 3.0, L)  # wrapped into a 2.5 nm box: the cage split
    lines = ["Trp-cage wrapped", f"{len(X):5d}"]
    for k, (rn, nm, ri, x) in enumerate(zip(p.resn, p.names, p.resi, X / 10)):
        lines.append(f"{ri:5d}{rn:<5s}{nm:>5s}{k + 1:5d}{x[0]:8.3f}{x[1]:8.3f}{x[2]:8.3f}")
    lines.append(f"{L / 10:10.5f}{L / 10:10.5f}{L / 10:10.5f}")
    g = tmp_path / "w.gro"
    g.write_text("\n".join(lines) + "\n")
    top, _ = chem.load_topology(str(g))
    assert top.segments == [(0, 20)]
    d = np.linalg.norm(top.coords - top.coords[0] - (p.coords - p.coords[0]), axis=1)
    assert d.max() < 0.01
