"""Live constructions: the native Construction effect built, moved and keyed from a script, and proofs played on it."""
import math

from splinx import draw as sx
from splinx.anim import keys
from splinx.math import construct
from splinx.math import live as sm


def test_eval_agrees_with_the_python_construction():
    v = sm.construction_eval({
        "A": {"kind": "point", "x": -2.0, "y": 0.3},
        "B": {"kind": "point", "x": 2.5, "y": -0.4},
        "C": {"kind": "point", "x": 0.7, "y": 2.9},
        "H": {"kind": "orthocenter", "of": ["A", "B", "C"]},
    })
    G = construct.Construction(None)
    A, B, C = G.point(-2.0, 0.3), G.point(2.5, -0.4), G.point(0.7, 2.9)
    h = G.orthocenter(A, B, C).value()
    assert abs(v["H"][0] - h[0]) < 1e-12 and abs(v["H"][1] - h[1]) < 1e-12


def test_a_live_construction_moves_and_keys(tmp_path):
    with sx.doc("construct", 320, 200, out=str(tmp_path)):
        P = sx.Plot(10, 10, 300, 180, (-5, 5), (-3, 3))
        G = sm.construction(P)
        O = G.point(0, 0, "O")
        B = G.point(2, 0, "B")
        c = G.circle(O, B, "c")
        X = G.on(c, 1.0, "X")
        M = G.midpoint(X, B, "M")
        loc = G.locus(M, X, 0, 2 * math.pi, trace=True)
        assert set(G.parts) >= {"O", "B", "c", "X", "M", loc}
        v = G.values()
        assert abs(math.hypot(*v["X"]) - 2.0) < 1e-12
        G.move("B", x=3, y=0)
        assert abs(math.hypot(*G.values()["X"]) - 3.0) < 1e-12
        G.key("X", "t", 0, 0.0)
        G.key("X", "t", 2, math.pi)
        prop = "effect:math.construction:/objects/X/t"
        assert abs(keys.value_at(G.id, prop, 1) - math.pi / 2) < 0.6
        r = G.proof([{"kind": "given", "show": ["c", "O", "B"]}, {"show": ["X", "M"], "mark": []}], statements=False)
        assert len(r["steps"]) == 2


def test_proof_templates_place_whole_proofs(tmp_path):
    with sx.doc("proofs", 960, 540, out=str(tmp_path)):
        r = sm.proof_template("angleSum", statements=False)
        assert r["readouts"] == ["sum"] and len(r["steps"]) == 6


def test_construction_live_is_the_native_one(tmp_path):
    with sx.doc("live", 320, 200, out=str(tmp_path)):
        P = sx.Plot(10, 10, 300, 180, (-5, 5), (-3, 3))
        G = construct.Construction(P, live=True)
        assert isinstance(G, sm.LiveConstruction)
        A, B = G.point(-2, 0, "A"), G.point(2, 0, "B")
        X = G.intersect(G.circle(A, B), G.circle(B, A), 0, "X")
        assert abs(G.values()[X][1] - math.sqrt(12)) < 1e-12
