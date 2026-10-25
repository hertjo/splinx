"""Folding cartoons: ribbons from the Cα trace alone (guides from neighbour bonds), blended cross-sections and
arrowheads, per-frame secondary structure forming smoothly, and a folding trajectory in a World."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.chem import cartoon as C
from splinx.chem import foldview as V

DATA = os.path.join(os.path.dirname(__file__), "data")


@pytest.fixture(scope="module")
def pgb1():
    return chem.protein(os.path.join(DATA, "1pga.cif.gz"))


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
