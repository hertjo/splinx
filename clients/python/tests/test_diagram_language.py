"""Penrose's language features beyond the basics: indexed Substance, notation, symmetric predicates, literals,
namespaces, typed and local declarations, collect / listof / numberof, match_id, has label, ?[init], indexing,
constraint sugar, Penrose's match de-duplication, layering as one order."""
import os

import numpy as np
import pytest

from splinx import draw as sx
from splinx.diagram.lang import PenroseError, parse_domain, parse_style, parse_substance

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "diagram", "trios")

DOM = """
type Node
type Box
symmetric predicate Link(Node a, Node b)
predicate Weight(Node a, Number w)
predicate In(Node n, Box b)
constructor Pair(Node a, Node b) -> Box
notation "a ~~ b" ~ "Link(a, b)"
"""


def test_indexed_statements_with_conditions():
    d = parse_domain(DOM)
    sub = parse_substance("Node n_i for i in [0, 4]\nLink(n_i, n_j) for i in [0, 4], j in [0, 4] where j == (i + 1) % 5"
                          " && i != 2\n", d)
    assert list(sub.objects) == [f"n_{i}" for i in range(5)]
    assert sub.facts == [("Link", [f"n_{i}", f"n_{(i + 1) % 5}"]) for i in (0, 1, 3, 4)]


def test_notation_symmetric_and_literals():
    d = parse_domain(DOM)
    assert "Link" in d.symmetric
    sub = parse_substance('Node a, b\na ~~ b\nWeight(a, 3)\n', d)
    assert ("Link", ["a", "b"]) in sub.facts and ("Weight", ["a", "3"]) in sub.facts


STY = """
canvas { width = 400  height = 300 }
global {
  scalar gap = 40
  color ink = #ECE9FF
}
forall Node x, y {
  ensure vdist(x.icon.center, y.icon.center) > global.gap
}
forall Node n {
  n.icon = Circle { r: ?[12]  fillColor: global.ink }
  n.order = match_id
  n.total = match_total
  scale = 2
  n.double = scale * n.order
}
forall Node a; Node b where Link(a, b) as e {
  e.line = Line { start: a.icon.center  end: b.icon.center }
}
forall Node n where n has math label {
  n.tag = Equation { string: n.label  center: n.icon.center + (0, n.icon.r + 12) }
}
collect Node m into members
where In(m, bx)
foreach Box bx {
  bx.count = numberof members
  bx.mid = average(listof icon.center from members)
  bx.shape = Rectangle { center: bx.mid  width: 30 * bx.count  height: 30  fillColor: none }
  ensure bx.mid[0] > 0
}
"""


def test_style_features_compile_and_hold():
    sub = "Node a, b, c\nLink(b, a)\nIn(a, p)\nIn(b, p)\nBox p\nLabel a $a$\nLabel c \"c\"\n"
    D = sx.penrose(DOM, sub, STY, seed=2)
    sh = {s.name: s for s in D.shapes}
    assert D.solution.ok
    assert {"a.icon", "b.icon", "c.icon"} <= set(sh)
    assert "Link(b, a).line" in sh and len([n for n in sh if n.endswith(".line")]) == 1, "symmetric, matched once"
    assert "a.tag" in sh and "c.tag" not in sh, "has math label"
    assert sh["p.shape"].num("width") == pytest.approx(60), "numberof"
    mid = (sh["a.icon"].num("center") + sh["b.icon"].num("center")) / 2
    assert np.allclose(sh["p.shape"].num("center"), mid), "average(listof …)"
    assert mid[0] > D.x + D.W / 2 - 1e-6, "indexing a vector, in Penrose's coordinates"
    pts = [sh[f"{n}.icon"].num("center") for n in "abc"]
    for i in range(3):
        for j in range(i + 1, 3):
            assert np.linalg.norm(pts[i] - pts[j]) >= 40 - 0.5, "ensure a > b, one match per pair"
    assert sh["a.icon"].style["fill"].lower() == "#ece9ff"


def test_free_init_starts_where_asked():
    D = sx.penrose(DOM, "Node a\n", "forall Node n { n.icon = Circle { r: ?[17]  center: (?[30], ?[-20]) } }\n",
                   solve=False)
    s = D.shapes[0]
    x0 = D._start(0)
    D._x = None
    starts = [lo for (_, _, _, lo, hi) in D.free if lo == hi]
    assert sorted(starts) == sorted([17.0, D.x + D.W / 2 + 30, D.y + D.H / 2 + 20])
    assert len(x0) == 3 and s.kind == "circle"


def test_free_scalars_of_their_own():
    D = sx.penrose(DOM, "Node a\n", """canvas { width = 300  height = 300 }
global { x = ? }
forall Node n {
  n.icon = Circle { r: 10  center: (global.x, 0) }
  ensure global.x > 50
  encourage global.x == 80
}
""", seed=1)
    assert D.shapes[0].num("center")[0] - (D.x + 150) == pytest.approx(80, abs=1.0)


def test_matches_are_deduplicated_as_penrose_does():
    sty = "forall Node x; Node y { x.n = 1 }\nforall Node x; Node y where Link(x, y) { x.m = 1 }\n"
    st = parse_style(sty)
    assert len(st.blocks) == 2
    D = sx.penrose(DOM, "Node a, b, c\nLink(a, b)\n", "forall Node x; Node y {\n  x.icon = Circle { r: 5 }\n}\n"
                   "forall Node a; Node b where Link(a, b) {\n  a.edge = Line { start: a.icon.center  end: b.icon.center }\n}\n",
                   solve=False)
    names = [s.name for s in D.shapes]
    assert names.count("a.edge") + names.count("b.edge") == 1, "a symmetric fact matched once"


def test_the_matcher_scales():
    import time
    sub = "Node n_i for i in [0, 59]\nLink(n_i, n_j) for i in [0, 59], j in [0, 59] where j == (i + 1) % 60\n"
    sty = ("forall Node a; Node b; Node c where Link(a, b); Link(b, c) {\n  a.mark = Circle { r: 2 }\n}\n")
    t = time.time()
    D = sx.penrose(DOM, sub, sty, solve=False)
    assert time.time() - t < 3.0, "clauses are checked as variables are bound, not over every triple"
    assert 30 <= len(D.shapes) <= 60, "a path and its reverse are one match (the same facts, the same objects)"


def test_layering_is_one_order():
    sty = """forall Node n { n.a = Circle { r: 5 }  n.b = Circle { r: 6 }  n.c = Circle { r: 7 } }
forall Node n { layer n.a above n.c
  layer n.c above n.b }
"""
    D = sx.penrose(DOM, "Node x\n", sty, solve=False)
    assert [s.name for s in D.shapes] == ["x.b", "x.c", "x.a"]


def test_star_closure_link_trio():
    d, s, st = (open(os.path.join(HERE, "simplicial" + e)).read() for e in (".domain", ".substance", ".style"))
    sub = parse_substance(s, parse_domain(d))
    assert len([o for o, t in sub.objects.items() if t == "Face"]) == 6
    assert sub.defined["f_5"] == ("MkFace", ["c", "v_5", "v_0"]), "the fan closes: (i + 1) % 6"
    D = sx.penrose(d, s + "Picked(v_i) for i in [0, 5]\n", st, seed=5)
    assert D.solution.ok
    sh = {x.name: x for x in D.shapes}
    c = sh["c.icon"].num("center")
    assert np.allclose(c, [D.x + D.W / 2, D.y + D.H / 2]), "override center (0, 0)"
    ring = [sh[f"v_{i}.icon"].num("center") - c for i in range(6)]
    assert all(100 - 0.5 <= np.linalg.norm(v) <= 125 + 0.5 for v in ring)
    turn = sum(np.arctan2(u[0] * v[1] - u[1] * v[0], u @ v) for u, v in zip(ring, ring[1:] + ring[:1]))
    assert abs(abs(turn) - 2 * np.pi) < 1e-6, "the ring goes once around the centre"
    assert sh["v_0.icon"].style["fill"] == "#1eaaf3" and sh["c.icon"].style.get("fill", "").lower() == "#ece9ff"
    order = [x.name for x in D.shapes]
    assert order.index("f_0.shape") < order.index("s_0.line") < order.index("c.icon"), "faces, edges, vertices"


def test_language_mistakes_are_reported():
    d = parse_domain(DOM)
    with pytest.raises(PenroseError, match="line 1"):
        parse_substance("Node n_i for i in [0, 3] where i ===\n", d)
    with pytest.raises(PenroseError, match="collection"):
        sx.penrose(DOM, "Node a\n", "forall Node n { n.k = numberof nothing\n n.icon = Circle { r: n.k } }\n")
