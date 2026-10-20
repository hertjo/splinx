"""splinx.chem: readers (XYZ, SDF, PDB), bond inference, selections, PubChem lookups (mocked) with their cache, and
drawings."""
import os

import numpy as np
import pytest

from splinx import Session, chem
from splinx import draw as sx
from splinx.anim.morphs import capture
from splinx.chem import sources

WATER_XYZ = """3
water
O   0.000  0.000  0.000
H   0.957  0.000  0.000
H  -0.240  0.927  0.000
"""


def test_xyz_one_frame_and_many():
    m = chem.read_xyz(WATER_XYZ)
    assert m.elements == ["O", "H", "H"] and m.coords.shape == (3, 3) and m.comment == "water"
    assert sorted(map(tuple, m.bonds.tolist())) == [(0, 1), (0, 2)], "no H–H bond"
    moved = WATER_XYZ.replace("0.957", "1.100")
    frames = chem.read_xyz(WATER_XYZ + moved + "\n")
    assert isinstance(frames, list) and len(frames) == 2
    assert frames[1].coords[1, 0] == pytest.approx(1.1)
    with pytest.raises(ValueError, match="ends early"):
        chem.read_xyz("5\ncut\nO 0 0 0\n")


def test_xyz_from_a_file(tmp_path):
    p = tmp_path / "w.xyz"
    p.write_text(WATER_XYZ)
    assert len(chem.read_xyz(str(p))) == 3 and len(chem.molecule(str(p))) == 3


def test_bonds_inferred_on_benzene():
    b = chem.example("benzene")
    m = sx.Molecule(b.elements, b.coords)  # no bonds given: inferred from distances
    assert len(m.bonds) == 12 and set(m.orders.tolist()) == {1}
    els = np.array(m.elements)
    kinds = sorted("".join(sorted(els[list(p)])) for p in m.bonds.tolist())
    assert kinds.count("CC") == 6 and kinds.count("CH") == 6


def test_sdf_bond_orders_and_records():
    c = chem.example("caffeine")
    assert c.formula() == "C8H10N4O2" and len(c) == 24 and len(c.bonds) == 25
    assert sorted(c.orders.tolist()).count(2) == 4 and c.name == "caffeine"
    b = chem.example("benzene")
    assert sorted(b.orders.tolist()) == [1] * 9 + [2] * 3
    two = chem.read_sdf(sources.MOLS["water"] + "$$$$\n" + sources.MOLS["benzene"] + "$$$$\n")
    assert [len(m) for m in two] == [3, 12]


def test_pdb_with_and_without_conect():
    pdb = ("HETATM    1  O   HOH A   1       0.000   0.000   0.000  1.00  0.00           O\n"
           "HETATM    2  H1  HOH A   1       0.957   0.000   0.000  1.00  0.00           H\n"
           "HETATM    3  H2  HOH A   1      -0.240   0.927   0.000  1.00  0.00           H\n")
    m = chem.read_pdb(pdb + "END\n")
    assert m.elements == ["O", "H", "H"] and len(m.bonds) == 2
    m = chem.read_pdb(pdb + "CONECT    1    2\nEND\n")
    assert m.bonds.tolist() == [[0, 1]]


def test_element_table():
    for el in ("H", "C", "N", "O", "S", "P", "F", "Cl", "Br", "I"):
        r_cov, r_vdw, col = chem.ELEMENTS[el]
        assert 0.2 < r_cov < 1.6 and r_cov < r_vdw and len(col) == 7 and col.startswith("#")
    assert chem.ELEMENTS["H"][2] == "#ECE9FF" and chem.ELEMENTS["N"][2] == "#1EAAF3"
    assert len({chem.ELEMENTS[e][2] for e in ("H", "C", "N", "O", "S", "P", "Cl")}) == 7, "common elements differ"


def test_selections():
    c = chem.example("caffeine")
    assert c.select("N").tolist() == [2, 3, 4, 5]
    assert len(c.select("heavy")) == 14 and len(c.select("C", "O")) == 10
    assert len(c.select(ring=True)) == 9, "the purine's nine ring atoms"
    assert len(c.select("C", ring=False)) == 3, "the three methyl carbons"
    assert c.select([0, 3]).tolist() == [0, 3]
    assert len(chem.example("water").select(ring=True)) == 0
    assert c.atoms[2].element == "N" and len(c.atoms) == 24


# ---------------------------------------------------------------- PubChem, mocked
SDF = sources.MOLS["water"] + "$$$$\n"


@pytest.fixture
def pubchem(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_CHEM_CACHE", str(tmp_path / "cache"))
    calls = []

    def fake(url, data=None):
        calls.append((url, data))
        return fake.answer(url)
    fake.answer = lambda url: SDF
    monkeypatch.setattr(sources, "_get", fake)
    return fake, calls


def test_bundled_names_never_ask_pubchem(pubchem):
    _, calls = pubchem
    assert chem.molecule("Caffeine").formula() == "C8H10N4O2" and not calls


def test_fetched_once_then_cached(pubchem, tmp_path):
    _, calls = pubchem
    m = chem.molecule("aspirin")
    assert len(m) == 3 and m.name == "aspirin"
    assert calls[0][0].endswith("/compound/name/aspirin/SDF?record_type=3d")
    assert os.path.exists(tmp_path / "cache" / "name-aspirin.sdf")
    chem.molecule("aspirin")
    assert len(calls) == 1, "the second time comes from the cache"
    chem.molecule(cid=2244)
    assert calls[-1][0].endswith("/compound/cid/2244/SDF?record_type=3d")
    chem.molecule(smiles="CC(=O)Oc1ccccc1C(=O)O")
    assert calls[-1][0].endswith("/compound/smiles/SDF?record_type=3d") and b"smiles=" in calls[-1][1]
    chem.molecule("aspirin", refresh=True)
    assert len(calls) == 4


def test_2d_fallback_warns(pubchem):
    fake, calls = pubchem
    fake.answer = lambda url: None if url.endswith("3d") else SDF
    with pytest.warns(UserWarning, match="no 3D conformer"):
        chem.molecule("flatane")
    assert calls[-1][0].endswith("record_type=2d")


def test_unknown_and_offline(pubchem):
    fake, _ = pubchem
    fake.answer = lambda url: None
    with pytest.raises(LookupError, match="no compound"):
        chem.molecule("notamolecule")

    def offline(url):
        raise ConnectionError("no network")
    fake.answer = offline
    with pytest.raises(ConnectionError, match="couldn't reach PubChem.*isn't cached"):
        chem.molecule("ibuprofen")
    with pytest.raises(TypeError):
        chem.molecule("x", cid=1)


def test_from_smiles_names_rdkit_when_missing():
    try:
        import rdkit  # noqa: F401
    except ImportError:
        with pytest.raises(ImportError, match="pip install rdkit"):
            chem.from_smiles("O")


# ---------------------------------------------------------------- drawings
def test_drawing_is_depth_ordered_and_captured():
    c = chem.example("caffeine")
    for style in ("ball-and-stick", "spacefill", "sticks", "wireframe"):
        d = capture(lambda: chem.draw(c, 10, 10, 200, style=style, camera=sx.orbit(0.3)))
        assert d.items, style
        P = np.concatenate([it.points() for it in d.items])
        assert 5 < P[:, 0].min() and P[:, 0].max() < 215 and 5 < P[:, 1].min() and P[:, 1].max() < 215, style
    one = capture(lambda: chem.draw(chem.example("water"), 0, 0, 100, style="spacefill"))
    from splinx.chem.render import _LAYERS
    assert len(one.items) == 3 * len(_LAYERS), "the shading layers of each atom, no bonds"
    hl = capture(lambda: c.draw(0, 0, 200, highlight=c.select("N")))
    plain = capture(lambda: chem.draw(c, 0, 0, 200))
    assert len(hl.items) == len(plain.items) + 4 * 2, "a halo and a ring per highlighted atom"
    with pytest.raises(ValueError, match="style"):
        chem.draw(c, 0, 0, 100, style="cartoon")


def test_double_bonds_get_two_sticks():
    c = chem.example("caffeine")
    single = sx.Molecule(c.elements, c.coords, c.bonds)  # same bonds, all single
    n2 = len(capture(lambda: chem.draw(c, 0, 0, 200)).items)
    n1 = len(capture(lambda: chem.draw(single, 0, 0, 200)).items)
    assert n2 - n1 == 4 * 2 * 3, "four double bonds: one more stick per half, three bands each"


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_drawn_headless_vector_and_image(engine):
    c = chem.molecule("caffeine")

    def draw():
        chem.draw(c, 0, 0, 160, labels="heavy", highlight=c.select("O"))
        S = chem.draw(c, 160, 0, 160, render="image", camera=sx.orbit(0.2))
        assert S.img[..., 3].any(), "spheres and cylinders were rasterized"

    sx.single("caffeine", 320, 160, draw)
    assert os.path.getsize(engine / "caffeine.pdf") > 5000
