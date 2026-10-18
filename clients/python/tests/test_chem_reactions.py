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


# ---------------------------------------------------------------- atom mapping and bond changes
def _el(r, side, nm):
    return (r.reactants if side == 0 else r.products)[nm[0]].elements[nm[1]]


def test_diels_alder_mapping_and_changes():
    r = chem.reaction("butadiene + ethylene -> cyclohexene")
    m = r.mapping
    assert len(m) == 16 and len(set(m.values())) == 16, "every atom paired once"
    assert all(_el(r, 0, k) == _el(r, 1, v) for k, v in m.items()), "same elements"
    ch = r.changes()
    assert ch["broken"] == [] and len(ch["formed"]) == 2 and len(ch["order"]) == 4
    inv = {v: k for k, v in m.items()}
    ends = {(0, 2), (0, 3)}  # butadiene's terminal carbons (3=1-2=4 in the record)
    for a, b in ch["formed"]:
        src = {inv[a], inv[b]}
        assert len(src & ends) == 1 and any(s[0] == 1 for s in src), "a diene end bonds to the dienophile"
    old = sorted(o for _, o, _ in ch["order"])
    assert old == [1, 2, 2, 2], "C2–C3 becomes double, the three double bonds single"


def test_sn2_mapping_and_user_override():
    r = chem.reaction("hydroxide + bromomethane -> methanol + bromide")
    m = r.mapping
    assert m[(0, 0)] == (0, 0) and m[(1, 0)] == (1, 0) and m[(1, 1)] == (0, 1), "O → O, Br → Br, C → C"
    ch = r.changes()
    assert ch["broken"] == [((1, 0), (1, 1))] and ch["formed"] == [((0, 0), (0, 1))] and not ch["order"]
    fe = chem.reaction("acetic acid + ethanol -> ethyl acetate + water")
    acid_oh = (0, 0)  # acetic acid's hydroxyl O
    ester_o = [i for i, e in enumerate(fe.products[0].elements) if e == "O"]
    water_o = (1, 0)
    fixed = chem.reaction("acetic acid + ethanol -> ethyl acetate + water", mapping={acid_oh: water_o})
    assert fixed.mapping[acid_oh] == water_o, "the hydroxyl leaves as water (labelling studies)"
    assert fixed.mapping[(1, 0)][0] == 0 and fixed.mapping[(1, 0)][1] in ester_o, "ethanol's O in the ester"
    assert len(fixed.changes()["broken"]) == 2
    with pytest.raises(ValueError, match="pairs"):
        chem.reaction("hydroxide + bromomethane -> methanol + bromide", mapping={(0, 0): (1, 0)}).mapping


def test_products_turned_to_lie_like_their_reactants():
    r = chem.reaction("hydroxide + bromomethane -> methanol + bromide").place(0, 0, 600)
    st = r.scheme.states["products"][0]
    o, c = r.products[0].select("O")[0], r.products[0].select("C")[0]
    assert st.P[o, 0] < st.P[c, 0] and abs(st.P[o, 1] - st.P[c, 1]) < 1, "HO–C, left to right, as they meet"
    d = chem.reaction("butadiene + ethylene -> cyclohexene").place(0, 0, 600)
    P = d.scheme.states["products"][0].P
    ring = d.products[0].select("C")
    ang = [np.degrees(np.arctan2(*(P[b] - P[a])[::-1])) % 30 for a, b in d.products[0].bonds.tolist()
           if a in ring and b in ring]
    assert np.allclose(np.minimum(ang, 30 - np.array(ang)), 0, atol=0.01), "bonds on the 30° grid"


# ---------------------------------------------------------------- the animation
def test_animation_ends_are_the_static_drawings():
    for txt in ("butadiene + ethylene -> cyclohexene", "hydroxide + bromomethane -> methanol + bromide"):
        r = chem.reaction(txt, above="Δ").place(5, 5, 500, lone_pairs=True)
        A = r.animate()
        _same(capture(lambda: A.frame(0)), capture(r.before))
        _same(capture(lambda: A.frame(1)), capture(r.after))
        S0, S1 = A.state(0), A.state(1)
        shown = S0.show > 0
        P0 = np.concatenate([s.P for s in r.scheme.states["reactants"]])
        assert np.allclose(S0.P[:len(P0)][shown[:len(P0)]], P0[shown[:len(P0)]]), "moving copy starts on them"
        P1 = np.concatenate([s.P for s in r.scheme.states["products"]])
        for k, p in enumerate(A.p_of):
            if p >= 0 and S1.show[k] > 0:
                assert np.allclose(S1.P[k], P1[p]), "and ends on the products"
        B = capture(lambda: r.animate(keep=False).frame(1))
        _same(B, capture(r.result))


def _same(d1, d2):
    assert len(d1.items) == len(d2.items)
    for a, b in zip(d1.items, d2.items):
        assert a.look.get("fill") == b.look.get("fill") and a.look.get("stroke") == b.look.get("stroke")
        assert np.allclose(a.points(), b.points(), atol=1e-6)


def test_animation_is_smooth_at_30_fps_and_keeps_atoms_apart():
    r = chem.reaction("butadiene + ethylene -> cyclohexene").place(0, 0, 560)
    A = r.animate()
    frames = [A.state(m).P[:A.U] for m in np.linspace(0, 1, 151)]  # a five-second play at 30 fps
    step = max(np.abs(np.diff(frames, axis=0)).max(axis=(1, 2)))
    assert step < 0.3 * r.scheme.B, "no jumps between frames"
    heavy = [k for k in range(A.U) if A.el[k] != "H"]
    for P in frames:
        d = np.linalg.norm(P[heavy, None] - P[None, heavy], axis=-1) + np.eye(len(heavy)) * 1e9
        assert d.min() > 0.5 * r.scheme.B, "atoms never run into each other"


def test_bonds_break_form_and_change_order_in_turn():
    r = chem.reaction("hydroxide + bromomethane -> methanol + bromide").place(0, 0, 560)
    A = r.animate()
    kinds = {typ for typ, *_ in A.bonds}
    assert kinds == {"keep", "break", "form"}
    brk = [k for k, b in enumerate(A.bonds) if b[0] == "break"][0]
    frm = [k for k, b in enumerate(A.bonds) if b[0] == "form"][0]
    g = lambda m, k: A.state(m).grow[k]  # noqa: E731
    assert g(0, brk) == 1 and g(1, brk) == 0 and g(0, frm) == 0 and g(1, frm) == 1
    assert g(0.2, brk) < 0.5 and g(0.2, frm) < 0.5, "the old bond goes before the new one comes"
    assert g(0.48, brk) == 0 and g(0.48, frm) == 1, "all of it in place, before the product moves"
    d = chem.reaction("butadiene + ethylene -> cyclohexene").place(0, 0, 560).animate()
    changed = [b for b in d.bonds if b[0] == "keep" and b[6]]
    assert len(changed) == 4
    merge = [b for b in changed if len(b[3]) == 2 and any(ln[5] == 0 for ln in b[3])]
    assert len(merge) == 3, "three second lines merge away"


def test_animation_in_a_timeline_and_its_frame_time():
    import time
    from splinx.anim.timeline import Sequence
    r = chem.reaction("hydroxide + bromomethane -> methanol + bromide", above="H₂O").place(0, 0, 500, lone_pairs=True)
    q = Sequence().add(r.before).wait(1).play(r.animate(), duration=4)
    q.size = (500, 120)
    _same(capture(lambda: q.at(0.5)), capture(r.before))
    _same(capture(lambda: q.at(5.0)), capture(r.after))
    A = r.animate()
    capture(lambda: A.frame(0.5))
    t = time.perf_counter()
    for k in range(30):
        capture(lambda: A.frame(k / 30))
    assert (time.perf_counter() - t) / 30 < 0.03, "a frame well within 1/30 s"


def _reactions():
    return [chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ"),
            chem.reaction(["hydroxide", "bromomethane"], ["methanol", "bromide"], above="H₂O"),
            chem.reaction("acetic acid + ethanol -> ethyl acetate + water", above="H₂SO₄", below="Δ",
                          mapping={(0, 0): (1, 0)})]


def test_every_frame_is_clean():
    """No frame has letters overlapping letters, or lines through letters: the reaction happens in place, the
    product moves in a lane clear of the arrow, and the reactants come back only once it has left."""
    for r in _reactions():
        r.place(20, 60, 560, lone_pairs=True)
        A = r.animate()
        for k in range(61):
            msgs = []

            def frame():
                _check.begin(600, 300)
                A.frame(k / 60)
                msgs.extend(_check.report())
            capture(frame)
            assert not msgs, (r, k, msgs)


def test_the_product_forms_in_place_then_travels_in_a_lane():
    for r in _reactions():
        S = r.place(20, 60, 560).scheme
        A = r.animate()
        mid = A.state(0.49)
        prod = A.p_of >= 0
        on = prod & (mid.show[:A.U] > 0)
        assert mid.P[:A.U][on, 0].max() < S.x0, "formed left of the arrow"
        for m in np.linspace(0.5, 1, 41):
            P = A.state(m).P[:A.U][on]
            over = (P[:, 0] > S.x0 - 0.3 * S.B) & (P[:, 0] < S.x1 + 0.3 * S.B)
            assert not over.any() or np.abs(P[over, 1] - S.y).min() > 0.6 * S.B, (r, m)
        lanes = {A.rise > 0}
        assert lanes == ({False} if r.below and not r.above else {True}), "the side without conditions"


# ---------------------------------------------------------------- curly arrows
def _sn2():
    r = chem.reaction(["hydroxide", "bromomethane"], ["methanol", "bromide"]).place(20, 30, 560, lone_pairs=True)
    me = r.reactant(1)
    c = int(me.molecule.select("C")[0])
    br = int(me.molecule.select("Br")[0])
    return r, r.reactant(0), me, c, br


def test_curly_arrow_ends_where_it_is_aimed():
    r, oh, me, c, br = _sn2()
    B = r.scheme.B
    a = chem.curly(oh.lone_pair(0), me.atom(c))
    Q = a.points()
    S = oh.state()
    assert np.linalg.norm(Q[0] - S.P[0]) < 1.0 * B, "the tail at O's lone pair"
    pair = S.P[0] + 0.6 * S.sz["lt"] * np.array([np.cos(S.lp[0]), np.sin(S.lp[0])]).T
    assert np.linalg.norm(pair - Q[0], axis=1).min() < 0.3 * B, "… at its dots"
    assert 0.05 * B < np.linalg.norm(Q[3] - me.xy(c)) < 0.4 * B, "the tip just short of C"
    b = chem.curly(me.bond(c, br), me.atom(br))
    Q = b.points()
    mid = (me.xy(c) + me.xy(br)) / 2
    assert np.linalg.norm(Q[0] - mid) < 0.2 * B, "from the bond's middle"
    assert np.linalg.norm(Q[3] - me.xy(br)) < 0.6 * B and np.linalg.norm(Q[3] - me.xy(br)) > 0.2 * B, "to Br"
    d = chem.reaction("butadiene + ethylene -> cyclohexene").place(20, 30, 560)
    D, E = d.reactant(0), d.reactant(1)
    f = chem.curly(D.bond(1, 3), (D.atom(3), E.atom(1)))
    gap = (D.xy(3) + E.xy(1)) / 2
    assert np.linalg.norm(f.points()[3] - gap) < 0.3 * d.scheme.B, "to where the new bond forms"


def test_curly_arrows_curve_outside_and_clear_letters():
    from splinx.chem.mechanism import _bezier
    r, oh, me, c, br = _sn2()
    B = r.scheme.B
    for a in (chem.curly(oh.lone_pair(0), me.atom(c)), chem.curly(me.bond(c, br), me.atom(br))):
        X = _bezier(a.points(), 40)[4:-4]
        letters = [st.P[i] for st in r.scheme.states["reactants"] for i in np.flatnonzero(st.lab > 0)]
        own = {tuple(oh.xy(0)), tuple(me.xy(br))}
        others = [p for p in letters if tuple(p) not in own]
        if others:
            assert np.linalg.norm(X[:, None] - np.array(others)[None], axis=-1).min() > 0.5 * B
        Q = a.points()
        chord = (Q[0] + Q[3]) / 2
        atoms = np.concatenate([s.P[s.show > 0] for s in r.scheme.states["reactants"]])
        bulge = _bezier(Q, 3)[1]
        assert np.linalg.norm(atoms - bulge, axis=1).min() > 0.3 * B and np.linalg.norm(bulge - chord) > 0.3 * B
    msgs = []

    def draw():
        _check.begin(600, 200)
        r.draw()
        chem.curly(oh.lone_pair(0), me.atom(c))()
        chem.curly(me.bond(c, br), me.atom(br))()
        msgs.extend(_check.report())
    capture(draw)
    assert not msgs, msgs


def test_curly_heads_and_animation():
    r, oh, me, c, br = _sn2()
    pair = capture(chem.curly(oh.lone_pair(0), me.atom(c)))
    hook = capture(chem.curly(oh.lone_pair(0), me.atom(c), kind="single"))
    heads = lambda d: [it for it in d.items if it.look.get("fill")]  # noqa: E731
    assert len(heads(pair)) == 1 and len(heads(hook)) == 1
    assert len(heads(pair)[0].points()) > len(heads(hook)[0].points()), "a fish-hook has one barb"
    a = chem.curly(oh.lone_pair(0), me.atom(c))
    half = capture(lambda: a.draw(0.5))
    full = capture(a)
    P = lambda d: np.concatenate([it.points() for it in d.items])  # noqa: E731
    assert P(half)[:, 0].max() < P(full)[:, 0].max(), "drawn in from the tail"
    assert capture(lambda: sx.Create(a).draw(0.5)).items, "sx.Create works on it"
    from splinx.anim.timeline import Sequence
    q = Sequence().add(r.before).play(a.animate(), duration=1)
    q.size = (600, 200)
    assert len(capture(lambda: q.at(1.0)).items) == len(capture(r.before).items) + len(full.items)
    with pytest.raises(ValueError, match="kind"):
        chem.curly(oh.lone_pair(0), me.atom(c), kind="triple")
    with pytest.raises(TypeError):
        chem.curly((1, 2), me.atom(c))
    with pytest.raises(ValueError, match="lone pair"):
        chem.curly(me.lone_pair(c), me.atom(br)).points()


def test_lone_pairs_on_chosen_atoms():
    r = chem.reaction(["hydroxide", "bromomethane"], ["methanol", "bromide"])
    r.place(0, 0, 500, lone_pairs=[r.reactant(0).atom(0)])
    S = r.scheme
    assert len(S.states["reactants"][0].lp[0]) == 3
    br = int(r.reactants[1].select("Br")[0])
    assert len(S.states["reactants"][1].lp[br]) == 0 and len(S.states["products"][1].lp[0]) == 0


# ---------------------------------------------------------------- textbook reactions
def test_textbook_reactions_are_bundled_and_mapped():
    for name in ("sn2", "diels-alder", "acid-base", "esterification"):
        m = chem.textbook(name)
        assert m.reaction.mapping and name in repr(m)
    with pytest.raises(KeyError, match="have"):
        chem.textbook("wittig")
    sn2 = chem.textbook("SN2").reaction
    ch = sn2.changes()
    assert ch["broken"] == [((1, 0), (1, 1))] and ch["formed"] == [((0, 0), (0, 1))]
    ab = chem.textbook("acid-base").reaction
    ch = ab.changes()
    assert ch["broken"] == [((0, 0), (0, 7))] and ch["formed"] == [((1, 0), (1, 1))] or \
        ch["formed"] == [((1, 0), (1, 2))], "the acid's O–H breaks, water's new O–H forms"
    assert chem.textbook("esterification").reaction.mapping[(0, 0)] == (1, 0), "the hydroxyl leaves as water"


def test_sn2_walden_inversion():
    mech = chem.textbook("sn2").place(20, 60, 560)
    S = mech.reaction.scheme
    before, after = S.states["reactants"][1], S.states["products"][0]
    c0, c1 = before.P[1], after.P[1]
    hs = [2, 3, 4]
    assert all(before.P[h, 0] < c0[0] + 0.5 for h in hs[1:]), "the umbrella opens away from Br (left)"
    assert all(after.P[h, 0] > c1[0] - 0.5 for h in hs[1:]), "… and after the attack to the right"
    kinds = lambda st: sorted(int(k) for k in st.kind if k)  # noqa: E731
    assert kinds(before) == kinds(after) == [1, 6], "one wedge and one hash at both ends"
    br = before.P[0]
    o = S.states["reactants"][0].P[0]
    assert o[0] < c0[0] < br[0] and abs(o[1] - c0[1]) < 1 and abs(br[1] - c0[1]) < 1, "O, C, Br in a line"
    attack = mech.arrows[0].points()
    assert attack[0][0] < c0[0] and np.linalg.norm(attack[3] - c0) < 0.5 * S.B, "from the back, onto carbon"


def test_transition_state_held_with_partial_bonds_and_brackets():
    mech = chem.textbook("sn2").place(20, 60, 560)
    A = mech.animate()
    assert A.ts
    St = A.state(0.3)
    dashed = [k for k, b in enumerate(A.bonds) if b[0] in ("break", "form")]
    assert all(St.dash[k] == 1 for k in dashed) and all(St.grow[k] == 1 for k in dashed), "both half bonds"
    P = St.P[:A.U]
    assert np.allclose(A.state(0.22).P[:A.U], P) and np.allclose(A.state(0.38).P[:A.U], P), "held still"
    o, c, br = A.r_of.tolist().index(0), A.r_of.tolist().index(3), A.r_of.tolist().index(2)
    assert abs(P[o, 1] - P[c, 1]) < 1 and abs(P[br, 1] - P[c, 1]) < 1, "O–C–Br in a line"
    marks = capture(lambda: A.frame(0.3))
    plain = capture(lambda: paint_only(A, 0.3))
    assert len(marks.items) > len(plain.items) + 3, "brackets, ‡ and two δ−"
    assert [s for k, s in A.delta] == [-1, -1], "δ− on O and Br"


def paint_only(A, m):
    from splinx.chem.flat import paint
    paint(A.state(m))


def test_textbook_frames_and_drawings_are_clean():
    for name in ("sn2", "diels-alder", "acid-base", "esterification"):
        mech = chem.textbook(name).place(20, 80, 560)
        A = mech.animate()
        for k in [None] + list(range(41)):
            msgs = []

            def frame():
                _check.begin(600, 360)
                mech.draw() if k is None else A.frame(k / 40)
                msgs.extend(_check.report())
            capture(frame)
            assert not msgs, (name, k, msgs)


def test_example_scripts_compile():
    import os
    import py_compile
    here = os.path.join(os.path.dirname(__file__), "..", "examples", "chem")
    for n in ("sn2.py", "diels_alder.py", "acid_base.py", "sn2_to_3d.py"):
        py_compile.compile(os.path.join(here, n), doraise=True)


def test_with_drawing_places_atoms_and_wedges():
    m = chem.example("ethanol")
    a, b = [i for i, e in enumerate(m.elements) if e != "H"][:2]
    d = m.with_drawing({a: (0.0, 0.0), b: (1.0, 0.0)})
    assert np.allclose(d.coords2d[b] - d.coords2d[a], [1.0, 0.0]), "placed in bond lengths, y up"
    assert d.elements == m.elements and np.allclose(d.coords, m.coords), "the conformer stays"
    k, (c, h) = next((k, (i, j)) for k, (i, j) in enumerate(m.bonds.tolist()) if m.elements[j] == "H")
    assert abs(m.with_drawing(wedges={(c, h): "hashed"}).stereo[k]) == 6
    assert m.with_drawing(wedges={(h, c): "solid"}).stereo[k] == -1, "narrow end at the bond's second atom"
    with pytest.raises(ValueError, match="bonded"):
        m.with_drawing(wedges=[(a, a)])
    with pytest.raises(IndexError):
        m.with_drawing({99: (0, 0)})
