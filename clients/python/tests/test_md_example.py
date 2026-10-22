"""examples/chem/chignolin_data.py: the CLN025 topology from the CHARMM residue templates, its bond check, and the
examples compiling (the data itself is fetched by the example, not in the tests)."""
import os
import py_compile
import sys

import numpy as np
import pytest

from splinx import chem

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "chem")
sys.path.insert(0, HERE)
import chignolin_data as C  # noqa: E402


def test_cln025_template():
    atoms, bonds = C.template()
    assert len(atoms) == 166 and len(bonds) == 171
    assert [a[1] for a in atoms if a[2] == "CA"] == list(C.SEQUENCE)
    names = [a[2] for a in atoms]
    assert names[:4] == ["N", "H1", "H2", "H3"] and names[-3:] == ["C", "OT1", "OT2"]
    assert names.count("HN") == 8  # every residue but the N terminus and proline
    deg = np.bincount(np.array(bonds).ravel(), minlength=166)
    assert all(deg[i] == 1 for i, a in enumerate(atoms) if a[2].startswith("H"))


def test_cln025_bond_check_and_pdb(tmp_path):
    # the check on a glycine-like toy: N(H)–CA(H2)–C=O with covalent lengths
    toy = [(1, "GLY", n) for n in ("N", "HN", "CA", "HA1", "HA2", "C", "O")]
    tb = [(0, 1), (0, 2), (2, 3), (2, 4), (2, 5), (5, 6)]
    X = np.array([[0, 0, 0], [-0.6, 0.8, 0], [1.45, 0, 0], [1.8, -0.6, 0.85], [1.8, -0.6, -0.85], [2.0, 1.4, 0],
                  [1.3, 2.4, 0]], float)
    C.check_bonds(toy, tb, X)
    with pytest.raises(ValueError, match="doesn't fit"):
        C.check_bonds(toy, tb, X[[2, 1, 0, 3, 4, 5, 6]])  # N and CA exchanged: names that don't fit
    atoms, bonds = C.template()
    Y = np.c_[np.arange(166) * 3.0, np.zeros((166, 2))]
    with pytest.raises(ValueError, match="bonds too long"):
        C.check_bonds(atoms, bonds, Y)
    # the topology as a PDB: read back as CLN025 with its hydrogens
    Y[:, 1] = np.sin(np.arange(166))  # (any coordinates: names, residues and elements are what is checked)
    p = tmp_path / "cln025.pdb"
    C.write_pdb(p, atoms, Y)
    prot = chem.protein(str(p))
    assert len(prot.coords) == 166 and len(prot.res_name) == 10 and "".join(prot.res_name) == "".join(C.SEQUENCE)
    assert prot.elements.count("H") == sum(a[2].startswith("H") for a in atoms)


def test_md_examples_compile():
    for n in ("md_trajectory.py", "chignolin_data.py", "folding_funnel.py"):
        py_compile.compile(os.path.join(HERE, n), doraise=True)
