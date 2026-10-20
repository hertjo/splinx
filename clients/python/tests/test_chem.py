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
SDF2D = sources.MOLS2D["water"] + "$$$$\n"


@pytest.fixture
def pubchem(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_CHEM_CACHE", str(tmp_path / "cache"))
    calls = []

    def fake(url, data=None):
        calls.append((url, data))
        return fake.answer(url)
    fake.answer = lambda url: SDF2D if url.endswith("2d") else SDF
    monkeypatch.setattr(sources, "_get", fake)
    return fake, calls


def test_bundled_names_never_ask_pubchem(pubchem):
    _, calls = pubchem
    assert chem.molecule("Caffeine").formula() == "C8H10N4O2" and not calls


def test_fetched_once_then_cached(pubchem, tmp_path):
    _, calls = pubchem
    m = chem.molecule("aspirin")
    assert len(m) == 3 and m.name == "aspirin"
    assert [c[0].rsplit("/compound/", 1)[1] for c in calls] == ["name/aspirin/SDF?record_type=3d",
                                                                "name/aspirin/SDF?record_type=2d"]
    assert m.coords2d is not None and m.coords2d[0].tolist() == [2.5369, -0.155], "the 2D depiction comes along"
    assert os.path.exists(tmp_path / "cache" / "name-aspirin.sdf")
    assert os.path.exists(tmp_path / "cache" / "name-aspirin-2d.sdf")
    again = chem.molecule("aspirin")
    assert len(calls) == 2 and again.coords2d is not None, "the second time comes from the cache"
    chem.molecule(cid=2244)
    assert calls[-2][0].endswith("/compound/cid/2244/SDF?record_type=3d")
    chem.molecule(smiles="CC(=O)Oc1ccccc1C(=O)O")
    assert calls[-2][0].endswith("/compound/smiles/SDF?record_type=3d") and b"smiles=" in calls[-2][1]
    chem.molecule("aspirin", refresh=True)
    assert len(calls) == 8
    os.remove(tmp_path / "cache" / "name-aspirin-2d.sdf")  # cached by an older version: only the 2D is fetched
    assert chem.molecule("aspirin").coords2d is not None and calls[-1][0].endswith("record_type=2d")
    assert len(calls) == 9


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


# ---------------------------------------------------------------- 2D drawings and the unfolding
def _same(d1, d2):
    assert len(d1.items) == len(d2.items)
    for a, b in zip(d1.items, d2.items):
        assert a.look.get("fill") == b.look.get("fill") and a.look.get("stroke") == b.look.get("stroke")
        assert np.allclose(a.points(), b.points(), atol=1e-6)


def test_layout2d_from_the_depiction_or_the_best_plane():
    c = chem.example("caffeine")
    assert c.coords2d is not None and c.coords2d.shape == (24, 2)
    L = c.layout2d()
    heavy = c.select("heavy")
    hb = [p for p in c.bonds.tolist() if p[0] in heavy and p[1] in heavy]
    l2 = np.median([np.linalg.norm(L[i] - L[j]) for i, j in hb])
    l3 = np.median([np.linalg.norm(c.coords[i] - c.coords[j]) for i, j in hb])
    assert l2 == pytest.approx(l3), "the depiction is scaled to the conformer's bond lengths"
    assert np.allclose(L[heavy].mean(0), 0)
    b = chem.example("benzene")
    flat = sx.Molecule(b.elements, b.coords, b.bonds)  # no depiction: projected onto its plane
    P = flat.layout2d()
    d2 = np.linalg.norm(P[:, None] - P[None], axis=-1)
    d3 = np.linalg.norm(b.coords[:, None] - b.coords[None], axis=-1)
    assert np.allclose(d2, d3, atol=1e-3), "a planar molecule keeps its distances"


def test_alignment_moves_the_atoms_least_and_keeps_chirality():
    c = chem.example("caffeine")
    a = chem.align2d(c)
    heavy = a.select("heavy")
    target = np.c_[a.coords2d, np.zeros(len(a))][heavy]
    best = np.sum((a.coords[heavy] - target) ** 2)
    rng = np.random.default_rng(1)
    for _ in range(200):
        q = rng.normal(size=4)
        q /= np.linalg.norm(q)
        w, x, y, z = q
        R = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                      [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                      [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        assert np.sum((a.coords[heavy] @ R.T - target) ** 2) >= best - 1e-9
    vol = lambda P: np.linalg.det(P[[16, 17, 15]] - P[11])  # noqa: E731  a methyl group's handedness
    assert np.sign(vol(a.coords)) == np.sign(vol(c.coords)), "turned, never mirrored"
    assert np.allclose(np.linalg.norm(a.coords[:, None] - a.coords[None], axis=-1),
                       np.linalg.norm(c.coords[:, None] - c.coords[None], axis=-1)), "rigid"
    mirrored = sx.Molecule(c.elements, c.coords, c.bonds, c.orders, coords2d=c.coords2d * [1, -1])
    m = chem.align2d(mirrored)
    assert np.sum((m.coords[heavy] - np.c_[m.coords2d, np.zeros(24)][heavy]) ** 2) == pytest.approx(best, rel=1e-6), \
        "a mirrored drawing is flipped back"


def test_skeletal_and_structural():
    c = chem.example("caffeine")
    skel = capture(lambda: chem.draw(c, 0, 0, 200, style="skeletal"))
    full = capture(lambda: chem.draw(c, 0, 0, 200, style="structural"))
    assert skel.items and len(full.items) > len(skel.items), "structural writes every atom out"
    fills = {it.look.get("fill") for it in skel.items}
    assert chem.ELEMENTS["N"][2] in fills and chem.ELEMENTS["O"][2] in fills, "heteroatoms in their colours"
    assert sx.INK.upper() in {f.upper() for f in fills if f}, "lines in ink"
    assert chem.ELEMENTS["H"][2] not in fills, "hydrogens on carbon hidden"


def test_unfold_ends_are_the_static_drawings():
    c = chem.example("caffeine")
    U = chem.Unfold(c, 5, 5, 200)
    kw = dict(extent=U.extent, center=U.center)
    _same(capture(lambda: U.frame(0)), capture(lambda: chem.draw(U.molecule, 5, 5, 200, style="skeletal", **kw)))
    _same(capture(lambda: U.frame(1)), capture(lambda: chem.draw(U.molecule, 5, 5, 200, camera=U.cam_end, **kw)))
    near0 = capture(lambda: U.frame(1e-4))
    assert len(near0.items) > 0


def test_hydrogens_grow_out_of_their_atoms():
    c = chem.example("caffeine")
    U = chem.Unfold(c, 0, 0, 200)
    hs = U.molecule.select("H")
    parent = U.G.parent[hs]
    P0, r0 = U.state(0)
    assert np.allclose(P0[hs], P0[parent]) and np.all(r0[hs] == 0)
    P1, r1 = U.state(1)
    assert np.allclose(P1, U.molecule.coords) and np.allclose(r1, U.G.ra1)
    Pm, rm = U.state(0.6)
    out = np.linalg.norm(Pm[hs] - Pm[parent], axis=1)
    full = np.linalg.norm(P1[hs] - P1[parent], axis=1)
    assert np.all((0 < out) & (out < full)) and np.all((0 < rm[hs]) & (rm[hs] < r1[hs]))
    carbons = U.molecule.select("C")
    assert np.all(r0[carbons] > 0) and np.all(r0[U.molecule.select("N", "O")] == 0), "corners, then letters"
    steps = np.array([U.state(v)[0] for v in np.linspace(0, 1, 31)])
    assert np.abs(np.diff(steps, axis=0)).max() < 0.25, "no jumps between frames at 30 fps"


def test_reverse_and_the_timeline():
    c = chem.example("caffeine")
    U = chem.Unfold(c, 0, 0, 200)
    R = chem.to_2d(c, 0, 0, 200)
    _same(capture(lambda: R.draw(0)), capture(lambda: U.frame(1)))
    _same(capture(lambda: R.draw(1)), capture(lambda: U.frame(0)))
    from splinx.anim.timeline import Sequence
    q = Sequence().add(U.flat).wait(1).play(U, duration=2).play(U.orbit(turns=1), duration=2, ease="linear")
    q.size = (200, 200)
    _same(capture(lambda: q.at(0.5)), capture(U.flat))
    _same(capture(lambda: q.at(3.0)), capture(lambda: U.figure(U.cam_end)))
    _same(capture(lambda: q.at(5.0)), capture(lambda: U.figure(U.cam_end)))


# ---------------------------------------------------------------- textbook 2D: crossings, redrawn layouts, wedges
DATA = os.path.join(os.path.dirname(__file__), "data")


def _helicene():
    m = chem.read_sdf(os.path.join(DATA, "hexahelicene.sdf"))
    return sources._with_2d(m, chem.read_sdf(os.path.join(DATA, "hexahelicene-2d.sdf")))


def _cross(z_first=-0.6):
    """Two bonds crossing at 30 % along the first, 40 % along the second: atoms 0–1 at depth z_first, 2–3 at
    -z_first."""
    xy = np.array([[-0.6, 0.0], [1.4, 0.0], [0.0, -1.0], [0.0, 1.5]])
    z = np.array([z_first, z_first, -z_first, -z_first])
    return sx.Molecule(["C"] * 4, np.c_[xy, z], [[0, 1], [2, 3]], coords2d=xy)


def test_crossings_found_where_they_are():
    from splinx.chem.layout import crossings
    m = _cross()
    pairs, T = crossings(m.coords2d, m.bonds)
    assert pairs.tolist() == [[0, 1]] and np.allclose(T, [[0.3, 0.4]])
    pairs, _ = crossings(m.coords2d + [[0, 0], [0, 0], [5, 0], [5, 0]], m.bonds)
    assert len(pairs) == 0, "apart: no crossing"
    ring = np.array([[0, 0], [1, 0], [1, 1], [0, 1.0]])
    assert len(crossings(ring, [[0, 1], [1, 2], [2, 3], [3, 0]])[0]) == 0, "bonds sharing an atom don't cross"


def _bands(d):
    """The elongated shapes of a drawing (bond lines, wedges): (points, axis, widths at its two ends)."""
    out = []
    for it in d.items:
        Q = it.points()
        c = Q.mean(0)
        _, sv, Vt = np.linalg.svd(Q - c)
        if sv[0] < 2.5 * sv[1]:
            continue  # a disc
        x, y = (Q - c) @ Vt[0], (Q - c) @ Vt[1]
        ends = [np.ptp(y[x <= x.min() + 0.02 * np.ptp(x)]), np.ptp(y[x >= x.max() - 0.02 * np.ptp(x)])]
        out.append((Q, Vt[0], ends))
    return out


def test_the_bond_behind_is_broken_around_the_one_in_front():
    from splinx.chem.render import _line_width
    w0 = _line_width(200)
    for z_first, broken in ((-0.6, (1, 0)), (0.6, (0, 1))):  # bond 0 (horizontal) behind, then in front
        m = _cross(z_first)
        out = {}
        d = capture(lambda: out.setdefault("S", chem.draw(m, 0, 0, 200, style="skeletal")))
        L = m.layout2d()
        x, y, _ = out["S"].proj(*np.array([[L[2, 0]], [L[0, 1]], [0.0]]))
        X = np.array([x[0], y[0]])  # the crossing
        bands = _bands(d)
        assert len(bands) == 5, "four half bonds, the one through the crossing in two pieces"
        back = [Q for Q, ax, _ in bands if (abs(ax[0]) > abs(ax[1])) == bool(broken[0])]
        front = [Q for Q, ax, _ in bands if (abs(ax[0]) > abs(ax[1])) != bool(broken[0])]
        assert len(back) == 3 and len(front) == 2
        gap = min(np.linalg.norm(Q - X, axis=1).min() for Q in back)
        assert gap == pytest.approx(0.5 * w0 + 1.4 * w0, rel=0.08), "the front line's half width and a clearance"
        assert any(np.all((Q.min(0) - 0.1 <= X) & (X <= Q.max(0) + 0.1)) for Q in front), "the front runs through"
        assert len(_bands(capture(lambda: chem.draw(m, 0, 0, 200, style="ball-and-stick")))) > 5, "3D: no gaps"


def test_overlapping_depiction_is_redrawn_from_the_conformer():
    from splinx.chem.layout import is_bad, layout_problems
    h = _helicene()
    heavy = np.array([e != "H" for e in h.elements])
    flat = h._depiction()
    bad = layout_problems(flat, h.bonds, heavy)
    assert is_bad(bad) and bad["inside"] > 0, "PubChem's hexahelicene: terminal rings over the first ones"
    L, redrawn = h._layout()
    good = layout_problems(L, h.bonds, heavy)
    assert redrawn and good == {"close": 0, "inside": 0, "crossings": 0}
    hb = h.bonds[heavy[h.bonds[:, 0]] & heavy[h.bonds[:, 1]]]
    lengths = np.linalg.norm(L[hb[:, 0]] - L[hb[:, 1]], axis=1)
    assert lengths.std() / lengths.mean() < 0.06, "textbook rings: one bond length"
    c = chem.example("caffeine")
    assert not c._layout()[1] and np.allclose(c.layout2d(), c._depiction()), "a good depiction stays"
    U = chem.Unfold(h, 0, 0, 200)
    assert U.G.cue and U.G.back.max() == pytest.approx(1.0), "a helix: further back drawn thinner, dimmer"


def test_unfold_starts_from_the_textbook_drawing():
    for m in (_helicene(), _cross(), _chiral()):
        U = chem.Unfold(m, 5, 5, 200)
        kw = dict(extent=U.extent, center=U.center)
        _same(capture(lambda: U.frame(0)), capture(lambda: chem.draw(U.molecule, 5, 5, 200, style="skeletal", **kw)))
        _same(capture(lambda: U.frame(1)), capture(lambda: chem.draw(U.molecule, 5, 5, 200, camera=U.cam_end, **kw)))
        for v in np.linspace(0, 1, 16):
            assert capture(lambda: U.frame(v)).items


def _chiral(mirror=1.0):
    """CHFClBr: a tetrahedral stereocentre, H pointing at -z (or +z mirrored)."""
    s = 1 / np.sqrt(3)
    dirs = np.array([[0, 0, 0], [s, s, s * mirror], [-s, -s, s * mirror], [-s, s, -s * mirror], [s, -s, -s * mirror]])
    d = np.array([0, 1.35, 1.76, 1.93, 1.09])
    return sx.Molecule(["C", "F", "Cl", "Br", "H"], dirs * d[:, None], [[0, 1], [0, 2], [0, 3], [0, 4]])


def _section(d, origin, v, f):
    """The widest cut across the drawing's shapes perpendicular to v at origin + f v (pt), only near the line."""
    u = v / np.linalg.norm(v)
    n = np.array([-u[1], u[0]])
    a0 = f * np.linalg.norm(v)
    best = 0.0
    for it in d.items:
        Q = it.points() - origin
        al, ac = Q @ u, Q @ n
        cuts = []
        for i in range(len(Q)):
            j = (i + 1) % len(Q)
            if (al[i] - a0) * (al[j] - a0) < 0:
                t = (a0 - al[i]) / (al[j] - al[i])
                cuts.append(ac[i] + t * (ac[j] - ac[i]))
        if len(cuts) >= 2 and abs(np.mean(cuts)) < 3:
            best = max(best, float(np.ptp(cuts)))
    return best


def test_wedges_at_a_stereocentre():
    from splinx.chem.layout import stereo_bonds, stereocentres
    m, mm = _chiral(), _chiral(-1.0)
    assert stereocentres(m.elements, m.bonds, m.orders) == [0]
    w = stereo_bonds(m.elements, m.bonds, m.orders, m.layout2d(), m.coords)
    wm = stereo_bonds(mm.elements, mm.bonds, mm.orders, m.layout2d(), mm.coords)
    assert len(w) == 1 and w[0][1] == 0, "narrow end at the stereocentre"
    assert m.elements[m.bonds[w[0][0]].max()] != "H", "the wide end at a substituent, not the hydrogen"
    assert {w[0][2], wm[0][2]} == {1, 6}, "the mirror image: a wedge becomes a hash"
    # drawn: the solid wedge widens from the centre to the substituent
    k = w[0][0] if w[0][2] == 1 else wm[0][0]
    mol = m if w[0][2] == 1 else mm
    out = {}
    d = capture(lambda: out.setdefault("S", chem.draw(mol, 0, 0, 200, style="skeletal")))
    L = mol.layout2d()
    px, py, _ = out["S"].proj(L[:, 0], L[:, 1], np.zeros(5))
    centre, sub = np.array([px[0], py[0]]), int(mol.bonds[k].max())
    v = np.array([px[sub], py[sub]]) - centre
    widths = [_section(d, centre, v, f) for f in (0.1, 0.3, 0.45)]
    assert widths[0] < widths[1] < widths[2], "a wedge: narrow at the stereocentre, widening to the substituent"
    plain = int(mol.bonds[next(q for q in range(4) if q != k and mol.elements[mol.bonds[q].max()] != "H")].max())
    vp = np.array([px[plain], py[plain]]) - centre
    assert _section(d, centre, vp, 0.1) == pytest.approx(_section(d, centre, vp, 0.45), rel=0.03), "others plain"
    no = sx.Molecule(["C", "H", "H", "H", "Cl"], m.coords, m.bonds)
    assert stereo_bonds(no.elements, no.bonds, no.orders, no.layout2d(), no.coords) == [], "no stereocentre"


def test_record_wedges_kept_and_flipped_with_the_drawing():
    m = _chiral()
    flat = m.layout2d()
    rec = sx.Molecule(m.elements, m.coords, m.bonds, coords2d=flat, stereo=[0, 0, 0, 6])  # hash to the H
    G = chem.Unfold(rec, 0, 0, 200).G
    s = np.flatnonzero(G.wk)
    assert len(s) == 2 and set(G.bi[s]) == {3}, "the record's bond (to the hydrogen), both halves"
    assert not G.hidden[4] and G.labelled[4], "a wedged hydrogen is written out"
    stripes = len(capture(lambda: chem.draw(rec, 0, 0, 200, style="skeletal")).items)
    solid = len(capture(lambda: chem.draw(m, 0, 0, 200, style="skeletal")).items)
    assert stripes >= solid + 4, "a hashed wedge: a row of stripes where a solid one is two shapes"
    U = chem.Unfold(rec, 0, 0, 200)
    counts = [len(capture(lambda v=v: U.frame(v)).items) for v in (0, 0.3, 0.6)]
    assert counts[2] < counts[1], "the stripes widen into one stick"
