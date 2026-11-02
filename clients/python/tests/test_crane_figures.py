"""The redrawn figures of the discrete differential geometry notes: their mathematics checks out."""
import os
import runpy

import numpy as np
import pytest

from splinx.anim.morphs import capture

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "diagram", "crane")


def load(name):
    """The example's module namespace, without playing or exporting it."""
    import splinx.draw as sx
    real = sx.Anim.mp4
    sx.Anim.mp4 = lambda self, *a, **k: None
    try:
        return runpy.run_path(os.path.join(HERE, name), run_name="example")
    finally:
        sx.Anim.mp4 = real


def test_halfedge_orbits_are_faces_edges_and_vertices():
    g = load("halfedge_mesh.py")
    NEXT, TWIN, FACES = g["NEXT"], g["TWIN"], g["FACES"]

    def orbits(step):
        seen, out = set(), []
        for h in NEXT:
            if h in seen:
                continue
            o, x = [], h
            while x not in o:
                o.append(x)
                x = step(x)
            seen |= set(o)
            out.append(o)
        return out
    assert len(orbits(lambda h: NEXT[h])) == len(FACES)
    assert len({frozenset(h) for h in NEXT}) == len(g["EDGES"]), "each edge: its halfedge and (inside) its twin"
    assert all(TWIN[TWIN[h]] == h for h in NEXT if TWIN[h] in NEXT), "η is an involution"
    o, h = [], ("i", "j")   # an interior vertex: ρ∘η turns round it, through every halfedge leaving it
    while h not in o:
        o.append(h)
        h = NEXT[TWIN[h]]
    assert {x[0] for x in o} == {"i"} and len(o) == sum(1 for x in NEXT if x[0] == "i") == 3


def test_parallel_transport_turns_by_the_enclosed_area():
    g = load("parallel_transport.py")
    P0, Q0, R0, WS, U0 = g["P0"], g["Q0"], g["R0"], g["WS"], g["U0"]

    def angle(a, b, c):   # the triangle's angle at a
        u, v = b - (b @ a) * a, c - (c @ a) * a
        return np.arccos(np.clip(u @ v / np.linalg.norm(u) / np.linalg.norm(v), -1, 1))
    excess = angle(P0, Q0, R0) + angle(Q0, R0, P0) + angle(R0, P0, Q0) - np.pi
    turned = np.arccos(np.clip(WS[-1] @ U0, -1, 1))
    assert turned == pytest.approx(excess, rel=2e-3), "holonomy = ∫K dA = the spherical excess"


def test_hodge_star_duals_are_circumcentric():
    g = load("hodge_star.py")
    a, b = g["DUAL_EDGE"]
    R = g["RHOMB"]
    assert abs((b - a) @ (R[3] - R[1])) < 1e-9, "the dual edge crosses the primal edge at right angles"
    tri = g["TRI"]
    d = [np.linalg.norm(g["DUAL_VERT"] - p) for p in tri]
    assert np.ptp(d) < 1e-9


def test_two_vectors_keep_their_area():
    g = load("two_vectors.py")
    for k in range(3):
        for t in np.linspace(0, 2, 9):
            u, v = g["shape"](k, t)
            assert abs(u[0] * v[1] - u[1] * v[0]) == pytest.approx(g["AREA"])


@pytest.mark.parametrize("name", ["halfedge_mesh.py", "hodge_star.py", "circulation_flux.py", "two_vectors.py",
                                  "parallel_transport.py"])
def test_each_figure_draws(name):
    g = load(name)
    for v in [x for x in g.values() if type(x).__name__ == "Value"]:
        v.set(1.0) if hasattr(v, "set") else None
    for f in [x for k, x in g.items() if callable(x) and k in ("mesh", "figure", "figure_halfedges", "first",
                                                                  "three", "orientation", "text", "title")]:
        capture(f)
