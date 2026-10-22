"""Protein cartoons: the spline mesh (one piece per residue, outward normals, no half twists, arrowheads at the
strands' C-terminal ends), a few compound shapes per group of pieces, growth from the N terminus, level of detail,
and a protein in a World."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx import draw as sx
from splinx.anim.morphs import capture
from splinx.chem import cartoon as C

DATA = os.path.join(os.path.dirname(__file__), "data")


@pytest.fixture(scope="module")
def ubq():
    return chem.protein(os.path.join(DATA, "1ubq.cif.gz"))


def test_one_piece_per_residue_with_outward_normals(ubq):
    rb = C.Ribbon(ubq, 6, 10)
    assert list(rb.res) == list(range(76))
    assert len(rb.V) == len(rb.N) == len(rb.vt) == len(rb.vp)
    # outwards: every vertex's normal points away from the curve at its sample (the centre of its ring)
    g = rb.vp * 0 + np.arange(len(rb.V)) // rb.K
    centre = np.add.reduceat(rb.V, np.arange(0, len(rb.V), rb.K)) / rb.K
    out = np.einsum("ij,ij->i", rb.V - centre[g], rb.N)
    assert (out > -1e-6).mean() > 0.97
    # the triangles turn as their normals point
    F = rb.F
    gN = np.cross(rb.V[F[:, 1]] - rb.V[F[:, 0]], rb.V[F[:, 2]] - rb.V[F[:, 0]])
    assert (np.einsum("ij,ij->i", gN, rb.N[F].mean(1)) > 0).mean() > 0.97


def test_ribbons_never_make_a_half_twist(ubq):
    rb = C.Ribbon(ubq, 6, 10)
    W = rb.width_dirs
    same = rb.width_t[1:] - rb.width_t[:-1] < 0.6  # neighbouring samples along one segment
    dots = np.einsum("ij,ij->i", W[1:], W[:-1])[same]
    assert dots.min() > 0.0


def test_strands_end_in_arrowheads_pointing_n_to_c(ubq):
    rb = C.Ribbon(ubq, 8, 12)
    width = np.linalg.norm(rb.V - np.repeat(np.add.reduceat(rb.V, np.arange(0, len(rb.V), rb.K)) / rb.K, rb.K, 0),
                           axis=1)
    for code, a, b in ubq.elements_ss():
        if code != "E":
            continue
        last = rb.vp == b  # the strand's last residue: the arrowhead, widest at its base, narrow at the tip
        assert width[last].max() == pytest.approx(C._ARROW, abs=0.05)
        assert width[last & (rb.vt > b + 0.3)].max() < 0.8 * C._ARROW  # towards the C terminus: the tip
        mid = (rb.vp > a) & (rb.vp < b)
        if mid.any():
            assert width[mid].max() < 0.7 * C._ARROW


def _cartoon_shapes(p, size=400, **kw):
    return capture(lambda: p.draw(0, 0, size, camera=sx.Camera(-60, 20), **kw))


def test_a_few_shapes_per_group_of_pieces(ubq):
    d = _cartoon_shapes(ubq)
    n = len(d.items)
    assert 10 <= n <= 160, n  # 76 pieces: shared base fills, highlight bands, shade and rim per group
    fills = {it.look["fill"].upper() for it in d.items}
    assert {"#1EAAF3", "#6B67EE", "#C9C6FF"} <= fills  # helix, strand and coil (ss colours)
    assert not fills & {"#E8862A", "#FFA500"}


def test_grouped_pieces_never_overlap(ubq, monkeypatch):
    groups = []
    monkeypatch.setattr(C, "_emit", lambda world, group, box: groups.append(group))
    capture(lambda: ubq.draw(0, 0, 400, camera=sx.Camera(30, 50)))
    assert sum(len(g) for g in groups) > 60 and len(groups) < 60
    for g in groups:
        for i in range(len(g)):
            for j in range(i + 1, len(g)):
                a, b = g[i], g[j]
                ov = C._overlap(a["box"], np.array([b["box"]]))[0]
                neighbours = abs(a["pid"] - b["pid"]) == 1 and a["seg"] == b["seg"]
                assert ov <= (0.3 if neighbours else 0.0)


def test_growing_from_the_n_terminus(ubq):
    w = ubq.world()
    it = w.proteins[0]
    eye = chem.Eye(tuple(ubq.frame()[0]), -60, 20, 8.0)
    it.upto = 9.5
    capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert 9 <= it.last_pieces <= 11
    it.upto = None
    capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert it.last_pieces == 76
    g = ubq.grow(0, 0, 300)
    d = capture(lambda: g.draw(0.25))
    d2 = capture(lambda: g.draw(1.0))
    assert 0 < len(d.items) < len(d2.items)


def test_fewer_samples_when_small(ubq):
    w = ubq.world()
    it = w.proteins[0]
    small = it.ribbon(1.5)
    big = it.ribbon(15.0)
    assert small.S < big.S and len(small.V) < len(big.V) / 3
    assert all(r.S >= 2 for r in (small, big))


def test_colours_by_chain_rainbow_and_function():
    p = chem.protein(os.path.join(DATA, "1hsg.cif.gz"))
    ch = C.cartoon_colors(p, "chain")
    a, b = p.res_chain == "A", p.res_chain == "B"
    assert (ch[a] == ch[a][0]).all() and (ch[b] == ch[b][0]).all() and not np.allclose(ch[a][0], ch[b][0])
    rb = C.cartoon_colors(p, "rainbow")
    assert np.allclose(rb[0], C._rgb(["#1EAAF3"])[0]) and np.allclose(rb[98], C._rgb(["#9A93F5"])[0])
    f = C.cartoon_colors(p, lambda k: "#ECE9FF" if p.res_num[k] == 25 else "#5D9CEC")
    assert (f[p.res_num == 25] == C._rgb(["#ECE9FF"])[0]).all()


def test_a_protein_in_a_world_with_its_ligand_and_pocket():
    p = chem.protein(os.path.join(DATA, "1hsg.cif.gz"))
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(p, color="chain", sticks=p.pocket())
    assert isinstance(it, chem.ProteinItem) and len(it.ligand_items) == 1
    assert len(it.stick_items) == sum(p.res_name[r] != "GLY" for r in p.pocket())  # one per side chain
    it.turn = chem.turn((0, 0, 1), 90)
    it.at = np.array([5.0, 0.0, 0.0])
    eye = chem.Eye(tuple(p.frame()[0] + [5.0, 0, 0]), -60, 20, 6.0)
    d = capture(lambda: w.draw(0, 0, 500, 500, eye))
    lig = it.ligand_items[0]
    R, t, s = it.transform()
    assert np.allclose(lig.positions(), lig.coords @ R.T * s + t)  # the ligand moves with the cartoon
    fills = {x.look["fill"].upper() for x in d.items}
    assert not fills & {"#E8862A", "#FFA500"}
    assert len(d.items) < 600


def test_a_protein_in_a_world_moves_and_turns():
    p = chem.protein(os.path.join(DATA, "1hsg.cif.gz"))
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(p, color="chain", ligands=False)
    assert isinstance(it, chem.ProteinItem) and w.proteins == [it]
    eye = chem.Eye(tuple(p.frame()[0]), -60, 20, 6.0)
    d0 = capture(lambda: w.draw(0, 0, 500, 500, eye))
    it.at = np.array([10.0, 0.0, 0.0])
    d1 = capture(lambda: w.draw(0, 0, 500, 500, eye))
    R = eye.axes[0]
    shift = np.mean([x.center()[0] for x in d1.items]) - np.mean([x.center()[0] for x in d0.items])
    assert shift == pytest.approx(10.0 * R[0] * 6.0, rel=0.1)  # moved 10 Å along x on screen
    assert len(d0.items) < 400


def test_labels_and_highlight(ubq, monkeypatch):
    seen = []
    from splinx import draw as _d
    monkeypatch.setattr(_d, "tex", lambda s, *a, **k: seen.append(s) or 0.0)
    d = capture(lambda: ubq.draw(0, 0, 400, labels="resi 48", highlight=[47]))
    assert seen == [r"\textsf{Lys48}"]
    assert "#ECE9FF" in {x.look["fill"].upper() for x in d.items}


def test_a_translucent_surface_over_the_cartoon(ubq):
    s = ubq.surface("vdw")
    assert s is ubq.surface("vdw") and len(s.parts) == 1 and 20_000 < len(s.mesh) < 80_000  # kept, smooth, coarse
    d0 = capture(lambda: ubq.draw(0, 0, 400))
    d1 = capture(lambda: ubq.draw(0, 0, 400, surface=s))
    extra = len(d1.items) - len(d0.items)
    assert 1 <= extra <= 8
    last = d1.items[-1]
    assert (last.look.get("opacity") or 100) < 99  # the surface is drawn over the cartoon, translucent


def _texts(monkeypatch):
    from splinx import plaintext
    seen = []
    real = plaintext.text
    monkeypatch.setattr(plaintext, "text", lambda s, x, y, *a, **k: seen.append((s, x, y, k.get("opacity"))) or
                        real(s, x, y, *a, **k))
    return seen


def test_world_labels_on_residues_points_and_atoms(monkeypatch):
    p = chem.protein(os.path.join(DATA, "1hsg.cif.gz"))
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(p, color="chain", ligands=False, labels="resi 25 and name CA", label_atom="tip")
    assert [lb.text for lb in it.labels] == ["A:Asp25", "B:Asp25"]
    tip = it.labels[0].local
    assert p.names[np.flatnonzero((p.coords == tip).all(1))[0]] in ("OD1", "OD2"), "the side chain's end"
    c = tuple(p.frame()[0])
    w.label(np.asarray(c), "centre", offset=(30, -20), mark="ring")
    eye = chem.Eye(c, -60, 20, 6.0)
    seen = _texts(monkeypatch)
    capture(lambda: w.draw(0, 0, 500, 500, eye))
    assert [s for s, *_ in seen] == ["A:Asp25", "B:Asp25", "centre"]
    s, x, y, op = seen[2]
    px, py, _ = eye.project(c, 0, 0, 500, 500)
    assert x == pytest.approx(px + 30 + 2.5, abs=0.01), "text after the leader's end"
    assert abs(y - (py - 20)) < 16, "at the leader's end, or just off the labels drawn before it"
    assert np.allclose(it.positions("chain A and resi 25 and name CA"), p.coords[p.select("chain A and resi 25 and name CA")]
                       @ it.transform()[0].T * it.scale + it.transform()[1])
    seen.clear()
    it.upto = 20.0  # not grown to Asp25 yet: its labels wait
    capture(lambda: w.draw(0, 0, 500, 500, eye))
    assert [s for s, *_ in seen] == ["centre"]


def test_labels_hide_behind_the_eye_fade_in_fog_and_stay_on_the_panel(monkeypatch):
    w = chem.World(fog=(5.0, 25.0), haze=0.8, near=2.0)
    near = w.label((0.0, 0.0, 0.0), "here")
    w.label((0.0, 0.0, -30.0), "far")  # 30 Å behind the target: in the fog
    w.label((23.5, 0.0, 0.0), "at the right edge", offset=(40, 0))
    w.label((0.0, 0.0, 60.0), "behind")  # behind a perspective eye 40 Å away
    eye = chem.Eye((0.0, 0.0, 0.0), -90, 90, 10.0, distance=40)  # looking straight down
    seen = _texts(monkeypatch)
    d = capture(lambda: w.draw(0, 0, 500, 300, eye))
    got = {s: (x, y, op) for s, x, y, op in seen}
    assert "behind" not in got
    assert got["far"][2] < got["here"][2], "fog fades a label"
    from splinx.plaintext import textbox
    x = got["at the right edge"][0]
    assert x + textbox("at the right edge", 11)["w"] <= 500 - 2.9, "kept on the panel (moved to the other side)"
    assert all(-0.01 <= b[0] and b[2] <= 500.01 for b in (it.bbox() for it in d.items))
    near.opacity = 0.0
    seen.clear()
    capture(lambda: w.draw(0, 0, 500, 300, eye))
    assert "here" not in [s for s, *_ in seen]


def test_highlighted_residues_show_their_side_chains_in_the_highlight_colour():
    p = chem.protein(os.path.join(DATA, "1hsg.cif.gz"))
    asp = [p.residue("A", 25), p.residue("B", 25)]
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(p, color="chain", ligands=False, sticks=p.pocket(), highlight=asp, highlight_sticks=True,
               highlight_color="#ECE9FF")
    assert len(it.highlight_items) == 2 and all(hi in w.items for hi in it.highlight_items)
    assert sorted(it.highlight_items[0].molecule.elements) == ["C", "C", "C", "O", "O"], "Asp: CA CB CG OD1 OD2"
    assert np.allclose(it.highlight_items[0].G.base, [236, 233, 255]), "every atom in the highlight colour"
    stuck = {tuple(np.round(si.molecule.coords[0], 3)) for si in it.stick_items}
    assert not stuck & {tuple(np.round(hi.molecule.coords[0], 3)) for hi in it.highlight_items}, "not twice"
    it.at = np.array([5.0, 0.0, 0.0])
    it.sync()
    assert np.allclose(it.highlight_items[0].at, it.at), "they follow the cartoon"
    eye = chem.Eye(tuple(p.ca[asp[0]]), -60, 20, 20.0)
    d = capture(lambda: w.draw(0, 0, 500, 500, eye))
    assert len(d.items) > 0
    with pytest.raises(ValueError):
        w.add(p, highlight=asp, highlight_sticks="spheres")


def test_highlight_strength_fades_colours_and_side_chains_together():
    p = chem.protein(os.path.join(DATA, "1hsg.cif.gz"))
    asp = [p.residue("A", 25), p.residue("B", 25)]
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(p, color="chain", ligands=False, highlight=asp, highlight_sticks=True, highlight_color="#ECE9FF")
    chain = chem.cartoon_colors(p, "chain")
    assert it.highlight_strength == 1.0 and np.allclose(it.colors[asp], [236, 233, 255]), "full by default"
    it.highlight_strength = 0.0
    assert np.array_equal(it.colors, chain), "off: the colours under it, everywhere"
    it.sync()
    assert all(hi.opacity * hi.vis == 0.0 for hi in it.highlight_items), "its side chains gone"
    it.highlight_strength = 0.25
    it.sync()
    assert np.allclose(it.colors[asp], chain[asp] * 0.75 + np.array([236.0, 233.0, 255.0]) * 0.25)
    assert all(hi.vis == pytest.approx(0.25) for hi in it.highlight_items)
    it.highlight_strength = 7
    assert it.highlight_strength == 1.0, "clipped to 0–1"
    plain = w.add(p, ligands=False)
    plain.highlight_strength = 0.5  # nothing highlighted: nothing changes
    assert np.array_equal(plain.colors, chem.cartoon_colors(p, "ss"))


def test_ribbon_pieces_cover_their_residues_in_order():
    from splinx.chem.cartoon import Ribbon, cartoon_colors
    import os
    p = chem.protein(os.path.join(os.path.dirname(__file__), "data", "1hsg.cif.gz"))
    for S, K, n in ((8, 12, 1), (3, 8, 2), (2, 8, 6)):
        rb = Ribbon(p, S, K, "ribbon", n, cartoon_colors(p, "ss"))
        assert np.all(np.diff(rb.res) > 0), "one piece per residue or run of residues, N → C"
        assert len(rb.V) == len(rb.N) == len(rb.vt) == len(rb.vp) and rb.F.max() < len(rb.V)
        assert np.array_equal(np.unique(rb.vp), np.arange(len(rb.res))), "every piece has its vertices"
        assert len(rb.centre) == len(rb.res) and len(rb.width_t) == len(rb.width_dirs)
        # each piece's vertices lie on its own stretch of the curve, and the pieces follow N → C
        lo = np.minimum.reduceat(rb.vt, np.flatnonzero(np.r_[True, np.diff(rb.vp) != 0]))
        assert np.all(np.diff(lo[rb.seg == 0]) > 0)
