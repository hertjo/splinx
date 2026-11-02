"""Penrose's Domain, Substance and Style languages compiled onto sx.Penrose."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.diagram.lang import PenroseError, parse_domain, parse_style, parse_substance

DOMAIN = """
type Set
type Point
type Interval <: Set   -- a subtype
predicate Subset(Set s1, Set s2)
predicate Disjoint(Set a, Set b)
function Union(Set a, Set b) -> Set
"""

SUBSTANCE = """
Set A, B
Interval C
Point p
Subset(B, A)
Disjoint(C, A)
Label A $A$
Label B "B"
AutoLabel All
"""

STYLE = """
canvas { width = 500
         height = 360 }
forall Set x {
  x.icon = Circle { r: ?  fillColor: rgba(0.1, 0.6, 0.9, 0.25)  strokeColor: #1EAAF3  strokeWidth: 1.5 }
  x.text = Equation { string: x.label  fontSize: "18px" }
  ensure contains(x.icon, x.text, 2)
  ensure minSize(x.icon, 20)
}
forall Set x; Set y where Subset(x, y) {
  ensure contains(y.icon, x.icon, 6)
  layer x.icon above y.icon
}
forall Set x; Set y where Disjoint(x, y) { ensure disjoint(x.icon, y.icon, 10) }
forall Point p {
  p.dot = Circle { r: 4  fillColor: #ECE9FF  center: (?, ?) }
  p.tag = Text { string: "p"  fontSize: 12  center: p.dot.center + (0, 14) }
}
"""


def test_the_three_languages_parse():
    d = parse_domain(DOMAIN)
    assert d.types["Interval"] == "Set" and d.is_a("Interval", "Set") and not d.is_a("Point", "Set")
    assert d.predicates["Subset"] == ["Set", "Set"] and d.functions["Union"] == (["Set", "Set"], "Set")
    s = parse_substance(SUBSTANCE, d)
    assert s.objects == {"A": "Set", "B": "Set", "C": "Interval", "p": "Point"}
    assert ("Subset", ["B", "A"]) in s.facts
    assert s.labels["A"] == ("$A$", True) and s.labels["B"] == ("B", False) and s.labels["C"] == ("$C$", True)
    st = parse_style(STYLE)
    assert st.canvas == {"width": 500.0, "height": 360.0}
    assert [b.decls for b in st.blocks][1] == [("Set", "x"), ("Set", "y")]
    assert st.blocks[1].where == [("Subset", ["x", "y"], None, None)]


def test_a_trio_compiles_matches_and_solves():
    D = sx.penrose(DOMAIN, SUBSTANCE, STYLE, seed=1)
    names = [s.name for s in D.shapes]
    assert {"A.icon", "B.icon", "C.icon", "p.dot", "p.tag"} <= set(names), "the subtype C matched forall Set"
    assert names.index("B.icon") > names.index("A.icon"), "layer B above A"
    assert D.solution.ok
    sh = {s.name: s for s in D.shapes}
    a, b, c = sh["A.icon"], sh["B.icon"], sh["C.icon"]
    d_ab = np.linalg.norm(a.num("center") - b.num("center"))
    assert d_ab + float(b.num("r")) + 6 <= float(a.num("r")) + 0.5, "Subset(B, A)"
    assert np.linalg.norm(a.num("center") - c.num("center")) >= float(a.num("r") + c.num("r")) + 9.5, "Disjoint(C, A)"
    assert np.allclose(sh["p.tag"].num("center"), sh["p.dot"].num("center") + [0, -14]), "computed, 14 up (y up)"
    assert a.style["fill"] == "#1a99e6" and a.style["fill_opacity"] == pytest.approx(25) and a.style["stroke_width"] == 1.5


def test_mistakes_are_reported_with_their_line():
    d = parse_domain(DOMAIN)
    with pytest.raises(PenroseError, match="line 2"):
        parse_substance("Set A\nLoves(A, A)\n", d)
    with pytest.raises(PenroseError, match="line 1"):
        parse_domain("kind Set\n")
    with pytest.raises(PenroseError):
        sx.penrose(DOMAIN, "Set A\n", "forall Set x {\n  ensure hugs(x.icon, x.icon)\n}\n")
    with pytest.raises(PenroseError, match="isn't defined"):
        sx.penrose(DOMAIN, "Set A\n", "forall Set x {\n  x.icon = Circle { r: 10 }\n  ensure contains(x.icon, x.nothing)\n}\n")


def _shapes(D):
    return {s.name: s for s in D.shapes}


@pytest.mark.parametrize("name", ["sets", "graphs", "linear", "geometry"])
def test_bundled_domains_load_and_parse(name):
    from splinx.diagram.lang import DOMAINS, bundled
    assert name in DOMAINS
    domain, style = bundled(name)
    parse_domain(domain)
    assert parse_style(style).canvas == {"width": 640.0, "height": 440.0}


def test_an_unknown_bundled_domain_or_a_missing_style_is_an_error():
    with pytest.raises(PenroseError, match="sets, graphs"):
        sx.penrose(DOMAIN, "Set A\n")


def test_sets_domain_needs_only_a_substance():
    D = sx.penrose("sets", "Set A, B, C\nSubset(B, A)\nDisjoint(C, A)\nAutoLabel All\n", seed=3)
    assert D.solution.ok
    sh = _shapes(D)
    a, b = sh["A.icon"], sh["B.icon"]
    assert np.linalg.norm(a.num("center") - b.num("center")) + float(b.num("r")) <= float(a.num("r")) + 0.5


def test_graphs_draw_one_arrow_per_edge_between_its_nodes():
    D = sx.penrose("graphs", "Node a, b, c\nEdge(a, b)\nEdge(b, c)\nEdge(a, c)\nRoot(a)\nAutoLabel All\n", seed=3)
    assert D.solution.ok
    sh = _shapes(D)
    arrows = [n for n in sh if n.endswith(".arrow")]
    assert sorted(arrows) == ["Edge(a, b).arrow", "Edge(a, c).arrow", "Edge(b, c).arrow"], "`as e`: one per edge"
    a, b, e = sh["a.icon"].num("center"), sh["b.icon"].num("center"), sh["Edge(a, b).arrow"]
    mid = (e.num("start") + e.num("end")) / 2
    assert np.linalg.norm(mid - (a + b) / 2) < 2.0, "the arrow is centred between its nodes"
    assert sh["a.icon"].style["fill"] != sh["b.icon"].style["fill"], "Root(a) overrides its colour"


def test_linear_sum_and_orthogonality_hold():
    D = sx.penrose("linear", "VectorSpace X\nVector u, v\nw := Add(u, v)\nIn(u, X)\nIn(v, X)\nIn(w, X)\n"
                             "Orthogonal(u, v)\n", seed=3)
    assert D.solution.ok
    sh = _shapes(D)
    o = sh["X.origin"].num("center")
    u, v, w = (sh[f"{n}.arrow"].num("end") - o for n in "uvw")
    assert np.allclose(u + v, w, atol=1.0), "w := Add(u, v) matched and drawn as the sum"
    assert abs(u @ v) / (np.linalg.norm(u) * np.linalg.norm(v)) < 0.01


def test_geometry_midpoint_and_right_angle_hold():
    D = sx.penrose("geometry", "Point A, B, C, M\nSegment(A, B)\nSegment(B, C)\nSegment(C, A)\nMidpoint(M, A, B)\n"
                               "RightAngle(A, C, B)\nAutoLabel All\n", seed=3)
    assert D.solution.ok
    sh = _shapes(D)
    A, B, C, M = (sh[f"{n}.icon"].num("center") for n in "ABCM")
    assert np.allclose(M, (A + B) / 2, atol=0.5)
    ca, cb = A - C, B - C
    assert abs(ca @ cb) / (np.linalg.norm(ca) * np.linalg.norm(cb)) < 0.01
    assert np.allclose(sh["Segment(A, B).line"].num("start"), A)


def test_sets_intersecting_overlap_without_containing():
    D = sx.penrose("sets", "Set A, B\nIntersecting(A, B)\nAutoLabel All\n", seed=2)
    assert D.solution.ok
    sh = _shapes(D)
    a, b = sh["A.icon"], sh["B.icon"]
    d = np.linalg.norm(a.num("center") - b.num("center"))
    assert d < float(a.num("r") + b.num("r")) - 25
    assert d > abs(float(a.num("r") - b.num("r"))), "neither inside the other"


@pytest.mark.parametrize("name,sub", [
    ("simplicial", "Vertex a, b, c, d\nab := MkEdge(a, b)\nbc := MkEdge(b, c)\nca := MkEdge(c, a)\nbd := MkEdge(b, d)\n"
                   "cd := MkEdge(c, d)\nf := MkFace(a, b, c)\ng := MkFace(b, d, c)\nPicked(f)\nAutoLabel All\n"),
    ("exterior", "Vector u, v\nw := Wedge(u, v)\nOrthogonal(u, v)\nAutoLabel All\n"),
])
def test_ddg_domains_solve(name, sub):
    D = sx.penrose(name, sub, seed=3)
    assert D.solution.ok
    sh = {s.name: s for s in D.shapes}
    if name == "simplicial":
        f, g = sh["f.shape"].points().value, sh["g.shape"].points().value
        for P in (f, g):   # both turning the same way, as their constructors list them
            assert np.sum(P[:, 0] * np.roll(P[:, 1], -1) - P[:, 1] * np.roll(P[:, 0], -1)) < 0
        assert sh["f.shape"].style["fill"] != sh["g.shape"].style["fill"], "Picked(f)"
    else:
        o = sh["u.arrow"].num("start")
        u, v = sh["u.arrow"].num("end") - o, sh["v.arrow"].num("end") - o
        assert abs(u @ v) / np.linalg.norm(u) / np.linalg.norm(v) < 0.01
        assert np.allclose(sh["w.shape"].points().value, [o, o + u, o + u + v, o + v], atol=1e-6)
        assert sh["w.text"].style["text"] == "$u \\wedge v$"


def test_light_theme_for_white_pages():
    D = sx.penrose("sets", "Set A, B\nSubset(B, A)\nAutoLabel All\n", seed=2, theme="light")
    labels = [s for s in D.shapes if s.kind == "equation"]
    assert labels and all(s.style["color"].lower() == "#1a1f4a" for s in labels), "navy ink on white"
    dark = sx.penrose("sets", "Set A, B\nSubset(B, A)\nAutoLabel All\n", seed=2)
    assert all(s.style["color"].lower() == "#ece9ff" for s in dark.shapes if s.kind == "equation")


def test_drawing_calls_take_the_arguments_agents_guess():
    """From the agent log: sx.arrow(opacity=), sx.tex(opacity=), sx.dot(fill=, stroke=) used to fail."""
    from splinx.anim.morphs import capture
    d = capture(lambda: (sx.arrow((0, 0), (50, 0), opacity=40), sx.arrow((0, 0), (40, 30), tip="stealth", opacity=40),
                         sx.tex(r"$\alpha$", 10, 10, 20, opacity=30), sx.dot(5, 5, 3, fill="#ff0000", stroke="#000000")))
    looks = [it.look for it in d.items]
    assert [lk.get("opacity") for lk in looks[:5]] == [40, 40, 40, 40, 30.0]
    assert any(lk.get("fill") in ("#ff0000", "#FF0000") for lk in looks)
