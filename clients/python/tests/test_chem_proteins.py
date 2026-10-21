"""Proteins: mmCIF / PDB reading, residues and chains, ligands and waters, secondary structure, selections."""
import os

import numpy as np
import pytest

from splinx import chem

DATA = os.path.join(os.path.dirname(__file__), "data")
UBQ_CIF = os.path.join(DATA, "1ubq.cif.gz")
UBQ_PDB = os.path.join(DATA, "1ubq.pdb.gz")
TRPCAGE = os.path.join(DATA, "1l2y.pdb.gz")
HSG = os.path.join(DATA, "1hsg.cif.gz")

# 1UBQ's own records: helices 23-34 (α) and 56-59 (3₁₀), strands 1-7, 10-17, 40-45, 48-50, 64-72
UBQ_H = list(range(23, 35))
UBQ_G = list(range(56, 60))
UBQ_E = [*range(1, 8), *range(10, 18), *range(40, 46), *range(48, 51), *range(64, 73)]


@pytest.fixture(scope="module")
def ubq():
    return chem.protein(UBQ_CIF)


def test_ubiquitin_from_mmcif(ubq):
    assert len(ubq) == 76 and ubq.chains == ["A"]
    assert ubq.sequence()["A"] == "MQIFVKTLTGKTITLEVEPSDTIENVKAKIQDKEGIPPDQQRLIFAGKQLEDGRTLSDYNIQKESTLHLVLRLRGG"
    assert len(ubq.coords) == 660 and len(ubq.waters) == 58 and not ubq.ligands
    assert ubq.res_num[0] == 1 and ubq.res_num[-1] == 76 and ubq.segments == [(0, 76)]
    assert ubq.id == "1UBQ" and "UBIQUITIN" in ubq.title.upper()
    assert ubq.label(47) == "Lys48"


def test_secondary_structure_from_the_files_records(ubq):
    assert ubq.ss_source == "file"
    num = ubq.res_num.tolist()
    for k, n in enumerate(num):
        want = "H" if n in UBQ_H else "G" if n in UBQ_G else "E" if n in UBQ_E else "C"
        assert ubq.ss[k] == want, (n, ubq.ss[k], want)
    assert [e[0] for e in ubq.elements_ss()] == ["E", "E", "H", "E", "E", "G", "E"]


def test_pdb_and_mmcif_agree(ubq):
    p = chem.protein(UBQ_PDB)
    assert len(p) == len(ubq) and np.allclose(p.ca, ubq.ca) and "".join(p.ss) == "".join(ubq.ss)
    assert p.elements == ubq.elements


def test_secondary_structure_computed_from_hydrogen_bonds(ubq):
    p = chem.protein(UBQ_CIF)
    file_ss = p.ss.copy()
    ss = p.assign_ss()
    assert p.ss_source == "computed"
    # the main helix exactly; strands and coil within a residue or so at the elements' ends
    helix = np.isin(p.res_num, UBQ_H)
    assert (ss[helix] == "H").all()
    same = (ss == file_ss) | ((ss != "C") & (file_ss != "C") & ((ss == "E") == (file_ss == "E")))
    assert same.mean() > 0.8
    strand = ss == "E"
    assert (strand & (file_ss == "E")).sum() >= 0.7 * (file_ss == "E").sum()  # the authors' strands run longer
    assert not (strand & (file_ss != "E")).any()
    for lo, hi in ((1, 7), (10, 17), (40, 45), (48, 50), (64, 72)):  # every strand found
        assert strand[(p.res_num >= lo) & (p.res_num <= hi)].sum() >= 2


def test_nmr_models_and_a_tiny_peptide():
    p1 = chem.protein(TRPCAGE)
    p2 = chem.protein(TRPCAGE, model=2)
    assert len(p1) == len(p2) == 20 and p1.sequence()["A"] == "NLYIQWLKDGGPSSGRPPPS"
    assert not np.allclose(p1.coords, p2.coords)
    assert "H" in p1.elements  # NMR models carry hydrogens
    assert "".join(p1.ss[:9]) == "HHHHHHHHH"
    with pytest.raises(ValueError):
        chem.protein(TRPCAGE, model=5)
    p1.assign_ss()
    assert (p1.ss[2:7] == "H").all()


def test_ligands_waters_and_two_chains():
    p = chem.protein(HSG)
    assert p.chains == ["A", "B"] and len(p) == 198 and len(p.segments) == 2
    assert [lg.name for lg in p.ligands] == ["MK1"] and len(p.ligands[0].atoms) == 45
    lig = p.ligands[0].molecule
    assert len(lig) == 45 and len(lig.bonds) >= 47  # bonds by distance, rings closed
    assert len(p.waters) == 127
    pocket = [p.label(k) for k in p.pocket()]
    assert "A:Asp25" in pocket and "B:Asp25" in pocket and "A:Ile50" in pocket


def test_altlocs_keep_the_first():
    text = "\n".join([
        "ATOM      1  N   ALA A   1      11.104   6.134  -6.504  1.00  0.00           N",
        "ATOM      2  CA AALA A   1      11.639   6.071  -5.147  0.50  0.00           C",
        "ATOM      3  CA BALA A   1      11.739   6.171  -5.247  0.50  0.00           C",
        "ATOM      4  C   ALA A   1      13.149   5.939  -5.211  1.00  0.00           C",
        "ATOM      5  O   ALA A   1      13.762   6.413  -6.180  1.00  0.00           O", "END", ""])
    p = chem.protein(text)
    assert len(p.coords) == 4 and np.allclose(p.ca[0], [11.639, 6.071, -5.147])


def test_selections():
    p = chem.protein(HSG)
    a = p.select("chain A and resi 10-20")
    assert set(p.resi[a]) == set(range(10, 21)) and set(p.chain[a]) == {"A"}
    assert len(p.select("name CA")) == 198
    assert len(p.select("protein and name CA and chain B")) == 99
    assert set(p.resn[p.select("ligand")]) == {"MK1"}
    assert len(p.select("water")) == 127
    assert len(p.select("not water and not protein")) == 45
    near = p.select("byres (protein and within 4.5 of ligand)")
    assert set(p.residues_of(near)) == set(p.pocket())
    assert set(p.resn[p.select("resn ASP+GLY and resi 25-27")]) == {"ASP", "GLY"}
    assert len(p.select("element N and backbone")) == 198
    assert len(p.select("helix and name CA")) == int(np.isin(p.ss, ["H", "G"]).sum())
    assert len(p.select("(chain A or chain B) and not sidechain and name CB")) == 0
    with pytest.raises(ValueError):
        p.select("chain")
    with pytest.raises(ValueError):
        p.select("colour red")


def test_fetch_uses_the_cache(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_CHEM_CACHE", str(tmp_path))
    os.makedirs(tmp_path / "pdb")
    import gzip
    with gzip.open(UBQ_CIF, "rb") as f:
        (tmp_path / "pdb" / "1UBQ.cif").write_bytes(f.read())
    from splinx.chem import proteins
    monkeypatch.setattr(proteins, "_download", lambda url: (_ for _ in ()).throw(AssertionError("no network")))
    p = chem.protein("1ubq")
    assert len(p) == 76 and p.name == "1UBQ"
    with pytest.raises(ValueError):
        chem.protein("not an id")


def test_nucleotides_and_additives_are_not_drawn_as_ligands():
    rows = [
        "ATOM      1  N   GLY A   1       0.000   0.000   0.000  1.00  0.00           N",
        "ATOM      2  CA  GLY A   1       1.458   0.000   0.000  1.00  0.00           C",
        "ATOM      3  C   GLY A   1       2.009   1.420   0.000  1.00  0.00           C",
        "ATOM      4  O   GLY A   1       1.251   2.390   0.000  1.00  0.00           O",
        "ATOM      5  P    DA B   1      10.000   0.000   0.000  1.00  0.00           P",
        "ATOM      6  C1'  DA B   1      11.000   1.000   0.000  1.00  0.00           C",
        "HETATM    7  S   SO4 A 101      20.000   0.000   0.000  1.00  0.00           S",
        "HETATM    8  O1  SO4 A 101      21.400   0.000   0.000  1.00  0.00           O",
        "HETATM    9 ZN    ZN A 102      30.000   0.000   0.000  1.00  0.00          ZN", "END", ""]
    p = chem.protein("\n".join(rows))
    assert [lg.name for lg in p.ligands] == ["SO4", "ZN"] and list(p.nucleic) == [4, 5]
    assert list(p.select("nucleic")) == [4, 5] and p.elements[8] == "Zn"
    w = chem.World()
    it = w.add(p)
    assert [li.molecule.name for li in it.ligand_items] == ["ZN"]  # the sulfate is an additive
