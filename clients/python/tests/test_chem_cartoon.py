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
    R = eye.axes()[0]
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
