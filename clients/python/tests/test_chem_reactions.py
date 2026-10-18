"""splinx.chem reactions: charges from SDF records, schemes (parsing, conditions, layout, arrows, lone pairs)."""
import numpy as np
import pytest

from splinx import chem
from splinx import check as _check
from splinx import draw as sx
from splinx.anim.morphs import capture
from splinx.chem import flat, reactions

ION = """ion
  test

  2  1  0     0  0  0  0  0  0999 V2000
    0.0000    0.0000    0.0000 N   0  3  0  0  0  0  0  0  0  0  0  0
    1.0000    0.0000    0.0000 O   0  5  0  0  0  0  0  0  0  0  0  0
  1  2  1  0  0  0  0
M  END
"""


# ---------------------------------------------------------------- charges
def test_charges_from_the_atom_block_and_m_chg():
    m = chem.read_sdf(ION)
    assert m.charges.tolist() == [1, -1] and m.charge == 0, "atom block: 3 → +1, 5 → -1"
    m = chem.read_sdf(ION.replace("M  END", "M  CHG  1   1   2\nM  END"))
    assert m.charges.tolist() == [2, 0], "M  CHG replaces the atom block's charges"
    assert chem.molecule("hydroxide").charge == -1 and chem.molecule("bromide").charges.tolist() == [-1]
    assert chem.molecule("caffeine").charge == 0
    with pytest.raises(ValueError, match="charges"):
        sx.Molecule(["O"], [[0, 0, 0]], charges=[1, 2])
    assert chem.align2d(chem.molecule("hydroxide")).charge == -1, "copies keep their charges"


def test_bundled_reaction_molecules_and_aliases():
    for name, formula in (("bromomethane", "CH3Br"), ("methanol", "CH4O"), ("butadiene", "C4H6"),
                          ("ethylene", "C2H4"), ("cyclohexene", "C6H10"), ("acetic acid", "C2H4O2"),
                          ("ethanol", "C2H6O"), ("ethyl acetate", "C4H8O2"), ("ethene", "C2H4"),
                          ("1,3-butadiene", "C4H6")):
        m = chem.molecule(name)
        assert m.formula() == formula and m.coords2d is not None and len(m.bonds), name


# ---------------------------------------------------------------- reactions: parsing and conditions
def test_parse_a_reaction_string():
    assert reactions.parse("butadiene + ethylene -> cyclohexene") == (["butadiene", "ethylene"], ["cyclohexene"],
                                                                     "->")
    assert reactions.parse("acetic acid + ethanol ⇌ ethyl acetate + water")[2] == "<=>"
    assert reactions.parse("1,3-butadiene + ethene <=> cyclohexene")[0] == ["1,3-butadiene", "ethene"]
    assert reactions.parse("cyclohexene => butadiene + ethylene")[2] == "=>"
    with pytest.raises(ValueError, match="arrow"):
        reactions.parse("butadiene + ethylene")
    r = chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ")
    assert [m.formula() for m in r.reactants] == ["C4H6", "C2H4"] and r.products[0].formula() == "C6H10"
    assert "butadiene + ethylene -> cyclohexene" in repr(r)
    r = chem.reaction([chem.molecule("hydroxide"), "bromomethane"], ["methanol", "bromide"], arrow="⇌")
    assert r.arrow == "<=>" and r.reactants[1].formula() == "CH3Br"
    with pytest.raises(ValueError, match="arrow"):
        chem.reaction(["water"], ["water"], arrow="~>")


def test_conditions_as_latex():
    t = reactions.condition_tex
    assert t("H₂SO₄") == r"\textsf{H\textsubscript{2}SO\textsubscript{4}}"
    assert t("H2SO4") == t("H₂SO₄"), "digits after a formula's letters are subscripts"
    assert t("Δ, 2 h") == r"\textsf{$\Delta$, 2 h}", "a count stays a count"
    assert t("Fe³⁺") == r"\textsf{Fe\textsuperscript{3+}}"
    assert t(r"$h\nu$") == r"$h\nu$", "LaTeX is kept"


# ---------------------------------------------------------------- the scheme
def _boxes(S):
    """Each molecule's drawn box on the page (atoms shown, letters padded)."""
    out = []
    for side in ("reactants", "products"):
        for st in S.states[side]:
            P = st.P[st.show > 0]
            out.append((P.min(0) - 0.25 * S.B, P.max(0) + 0.25 * S.B))
    return out


def test_scheme_layout_in_order_on_one_line_without_overlaps():
    r = chem.reaction("acetic acid + ethanol <=> ethyl acetate + water", above="H₂SO₄", below="Δ, 2 h")
    S = r.place(20, 30, 600, lone_pairs=True).scheme
    x, y, w, h = S.box
    assert 20 <= x and x + w <= 620 + 1e-6 and h > 0
    boxes = _boxes(S)
    for (a0, a1), (b0, b1) in zip(boxes, boxes[1:]):
        assert a1[0] < b0[0], "left to right, apart"
    left, right = boxes[1], boxes[2]
    assert left[1][0] < S.x0 < S.x1 < right[0][0], "the arrow between the sides"
    mids = [(b0[1] + b1[1]) / 2 for b0, b1 in boxes]
    assert np.allclose(mids, S.y, atol=0.3 * S.B), "molecules centred on the arrow's line"
    hb = []
    for st in S.states["reactants"] + S.states["products"]:
        for a, b in zip(st.a, st.b):
            if st.show[a] and st.show[b]:
                hb.append(np.linalg.norm(st.P[a] - st.P[b]))
    assert np.median(hb) == pytest.approx(S.B, rel=0.02), "one bond length for every molecule"


def test_scheme_draws_clean_and_parts_on_demand():
    r = chem.reaction(["hydroxide", "bromomethane"], ["methanol", "bromide"], above="H₂O", below="25 °C")
    msgs = []

    def draw():
        _check.begin(640, 200)
        r.draw(10, 20, 620, lone_pairs=True)
        msgs.extend(_check.report())
    full = capture(draw)
    assert not msgs, msgs
    left = capture(lambda: r.draw(show="reactants"))
    arrow = capture(lambda: r.draw(show=("arrow",)))
    assert 0 < len(left.items) < len(full.items) and len(arrow.items) >= 2
    fills = {it.look.get("fill") for it in full.items}
    assert chem.ELEMENTS["O"][2] in fills and chem.ELEMENTS["Br"][2] in fills, "heteroatoms in their colours"
    assert capture(r.after).items and len(capture(r.before).items) == len(left.items)


def test_short_schemes_are_centred_not_blown_up():
    r = chem.reaction("butadiene + ethylene -> cyclohexene")
    S = r.place(0, 0, 900).scheme
    assert S.B <= 900 / 15 + 1e-9 and S.box[0] > 0, "centred in its width"
    assert r.place(0, 0, 900, bond=20).scheme.B == 20
    with pytest.raises(RuntimeError, match="place"):
        chem.reaction("butadiene + ethylene -> cyclohexene").draw()


def test_arrow_kinds():
    for kind in ("->", "<=>", "=>"):
        r = chem.reaction(["ethylene"], ["ethylene"], arrow=kind)
        d = capture(lambda: r.draw(0, 0, 300, show=("arrow",)))
        P = np.concatenate([it.points() for it in d.items])
        S = r.scheme
        assert P[:, 0].min() >= S.x0 - 1 and P[:, 0].max() <= S.x1 + 1, kind
    eq = capture(lambda: chem.reaction(["ethylene"], ["ethylene"], arrow="<=>").draw(0, 0, 300, show=("arrow",)))
    heads = [it for it in eq.items if it.look.get("fill")]
    assert len(heads) == 2, "an equilibrium: two half heads"


# ---------------------------------------------------------------- flat drawings: letters, lone pairs, double bonds
def test_lone_pairs_and_labels():
    F = flat.Flat(chem.molecule("hydroxide"))
    assert F.pairs[0] == 3 and F.labelled[0] and F.nh[0] == 1, "HO⁻: three lone pairs, its H in the label"
    assert flat.Flat(chem.molecule("bromide")).pairs.tolist() == [4]
    w = flat.Flat(chem.molecule("water"))
    assert w.pairs[0] == 2 and w._side(0) == -1, "H₂O, H written first"
    m = flat.Flat(chem.molecule("methanol"))
    assert m.pairs[m.mol.select("O")[0]] == 2 and m.pairs[m.mol.select("C")[0]] == 0
    S = m.state(0, 0, 30, lone_pairs=True)
    o = m.mol.select("O")[0]
    a = np.asarray(S.lp[o])
    bonds = [np.arctan2(*(S.P[j] - S.P[o])[::-1]) for j in m.nb[o] if S.show[j]]
    gap = lambda x, y: abs((x - y + np.pi) % (2 * np.pi) - np.pi)  # noqa: E731
    assert all(gap(p, b) > np.radians(50) for p in a for b in bonds), "lone pairs clear of the bonds"
    assert gap(a[0], a[1]) > np.radians(60), "and of each other"


def test_double_bond_lines_follow_the_textbook():
    c = flat.Flat(chem.molecule("cyclohexene"))
    S = c.state(0, 0, 30)
    k = int(np.flatnonzero(c.orders == 2)[0])
    lines = S.lines[k]
    assert [ln[1] for ln in lines] == [False, True], "a ring's second line is inside and shorter"
    lat = lines[1][0]
    i, j = S.a[k], S.b[k]
    nrm = np.array([-(S.P[j] - S.P[i])[1], (S.P[j] - S.P[i])[0]])
    ring = S.P[S.show > 0].mean(0)
    assert np.sign(nrm @ (ring - (S.P[i] + S.P[j]) / 2)) == np.sign(lat)
    e = flat.Flat(chem.molecule("ethylene")).state(0, 0, 30)
    assert [ln[0] for ln in e.lines[int(np.flatnonzero(e.order == 2)[0])]] == [-0.5, 0.5], "ethylene: centred"
    a = flat.Flat(chem.molecule("acetic acid"))
    st = a.state(0, 0, 30)
    co = int(np.flatnonzero(a.orders == 2)[0])
    assert [ln[0] for ln in st.lines[co]] == [-0.5, 0.5], "C=O with a neighbour on each side: centred"
