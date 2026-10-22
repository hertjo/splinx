"""Folding cartoons: ribbons from the Cα trace alone (guides from neighbour bonds), blended cross-sections and
arrowheads, per-frame secondary structure forming smoothly, and a folding trajectory in a World."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.anim.morphs import capture
from splinx.chem import cartoon as C
from splinx.chem import foldview as V

DATA = os.path.join(os.path.dirname(__file__), "data")


@pytest.fixture(scope="module")
def pgb1():
    return chem.protein(os.path.join(DATA, "1pga.cif.gz"))


@pytest.fixture(scope="module")
def run(tmp_path_factory):
    os.environ["SPLINX_CHEM_CACHE"] = str(tmp_path_factory.mktemp("fold-cache"))
    try:
        return chem.fold(os.path.join(DATA, "1l2y.pdb.gz"), frames=80, steps=40000, replicas=6, seed=3)
    finally:
        del os.environ["SPLINX_CHEM_CACHE"]


def _carbonyl_guides(p):
    G = p.coords[p._bb["O"]] - p.coords[p._bb["C"]]
    _, D = C._catmull(p.ca, np.arange(len(p), dtype=float))
    T = C._unit(D)
    return C._unit(G - (G * T).sum(1, keepdims=True) * T), T


def test_ca_guides_agree_with_the_carbonyls(pgb1):
    G = V.ca_guides(pgb1.ca)
    ref, T = _carbonyl_guides(pgb1)
    G = C._unit(G - (G * T).sum(1, keepdims=True) * T)
    cos = np.abs((G * ref).sum(1))
    for code in ("H", "E"):
        m = pgb1.ss == code
        m[[0, -1]] = False
        assert np.median(cos[m]) > 0.8, (code, np.median(cos[m]))
    # turned to agree along the chain: no half twists between neighbours
    assert ((G[1:] * G[:-1]).sum(1) > 0).all()
    # batched over frames as for one trace
    assert np.allclose(V.ca_guides(np.stack([pgb1.ca, pgb1.ca]))[1], V.ca_guides(pgb1.ca))


def test_blended_ribbon_with_whole_weights_is_the_plain_ribbon(pgb1):
    ss = np.array([("H" if c == "G" else c) for c in pgb1.ss.tolist()])
    ss = C._clean(ss)
    W = np.c_[ss == "C", ss == "H", ss == "E"].astype(float)
    e = ss == "E"
    A = (e & np.r_[~e[1:], True]).astype(float)
    plain = C.Ribbon(pgb1, 6, 10)
    blend = C.Ribbon(pgb1, 6, 10, weights=W, arrow=A)
    assert plain.V.shape == blend.V.shape and np.allclose(plain.V, blend.V, atol=1e-6)
    # halfway between coil and strand: the cross-section is halfway too, the arrowhead half grown
    half = C.Ribbon(pgb1, 6, 10, weights=0.5 * W + 0.5 * np.c_[np.ones(len(W)), np.zeros((len(W), 2))], arrow=0.5 * A)
    k = int(np.flatnonzero(A)[0])
    rad = lambda rb: np.linalg.norm(rb.V - np.repeat(np.add.reduceat(rb.V, np.arange(0, len(rb.V), rb.K)) / rb.K,  # noqa
                                                     rb.K, 0), axis=1)[rb.vp == k].max()
    # the base: half the arrowhead's width over half a strand's (a half-strand, half-coil residue)
    assert rad(half) == pytest.approx(0.5 * C._ARROW + 0.25 * (C._STRAND[0] + C._COIL[0]), abs=0.05)


def test_elements_form_gradually():
    ss = np.array([list("CCCCCCCC")] * 10 + [list("CHHHHHHC")] * 20 + [list("CEEECEEE")] * 20)
    W, A = V.ss_weights(ss, blend=3.0)
    assert np.allclose(W.sum(-1), 1.0)
    h = W[:, 3, 1]
    assert h[0] < 0.01 and h[20] > 0.99 and h[-1] < 0.01
    assert np.abs(np.diff(h)).max() < 0.2  # no pop: at most a fifth of the way per frame
    assert A[-1, 3] > 0.99 and A[-1, 7] > 0.99 and A[-1, 2] < 0.01  # arrowheads at the strands' last residues
    assert np.abs(np.diff(A[:, 3])).max() < 0.2


def test_a_folding_in_a_world(run):
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run)
    assert isinstance(it, V.FoldItem) and it in w.proteins and len(it) == len(run)
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 12.0)
    it.show(0.0)
    start = it.positions().copy()
    d0 = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert it.last_pieces >= 10 and len(d0.items) > 0
    it.show(1.0)
    end = it.positions()
    assert np.sqrt(((end - run.native) ** 2).sum(1).mean()) < 2.5
    assert np.sqrt(((start - run.native) ** 2).sum(1).mean()) > 3.0
    d1 = capture(lambda: w.draw(0, 0, 400, 400, eye))
    fills = {x.look["fill"].upper() for x in d1.items}
    assert "#1EAAF3" in fills  # the helix, formed
    assert (it.ss_now()[2:8] == "H").all()
    # in between frames: a cubic through them, and the frame cache follows u
    it.show(0.5)
    mid = it.positions().copy()
    it.show(0.5 + 0.5 / (len(run) - 1))
    assert 0 < np.abs(it.positions() - mid).max() < 6.0


def test_the_native_ghost_follows_and_stays_light(run):
    from splinx.chem import world as Wm
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run, ghost=0.2)
    g = it.ghost
    assert isinstance(g, V.NativeGhost) and g in w.proteins and g.flat and g.opacity == 0.2
    assert np.allclose(g.protein.ca, run.native)
    it.at = np.array([5.0, 0.0, 0.0])
    it.turn = chem.turn((0, 0, 1), 30)
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 12.0)
    fills = []
    orig = Wm._path
    Wm._path = lambda parts, fill, op, box: fills.append((fill.upper(), op)) or orig(parts, fill, op, box)
    try:
        capture(lambda: w.draw(0, 0, 400, 400, eye))
    finally:
        Wm._path = orig
    assert g.at is it.at and g.turn is it.turn and g.last_pieces > 5
    assert ("#9C9AE8", 0.2) in fills
    # no dark shading at the ghost's opacity (only the cartoon's own shade and rim use the background colour)
    dark = [op for f, op in fills if f == "#08072A"]
    assert all(abs(op - 0.2 * a) > 1e-9 for op in dark for a in (C._SHADE[1], C._RIM[1]))
    assert chem.World().add(run).ghost is None


def test_analysis_panels(run):
    k_end = len(run) - 1
    d0 = capture(lambda: chem.contact_map(run, 0, 0, 120, 0))
    d1 = capture(lambda: chem.contact_map(run, 0, 0, 120, k_end))
    count = lambda d, col: sum(len(it.subs) for it in d.items if (it.look.get("fill") or "").upper() == col)  # noqa
    assert count(d0, "#6B67EE") == count(d1, "#6B67EE") == len(run.contacts)  # the target: every native contact
    assert count(d1, "#1EAAF3") > count(d0, "#1EAAF3")  # contacts formed light up
    for key in ("q", "rmsd", "rg", "energy"):
        d = capture(lambda: chem.fold_series(run, key, 0, 0, 200, 60, k_end / 2))
        assert 5 <= len(d.items) <= 60
    d = capture(lambda: chem.fold_landscape(run, 0, 0, 120, 120, 10.5))
    assert 4 <= len(d.items) <= 60
    fills = {(it.look.get("fill") or "").upper() for it in d.items} | {(it.look.get("stroke") or "").upper()
                                                                    for it in d.items}
    assert not fills & {"#E8862A", "#FFA500", "#FF0000"}
