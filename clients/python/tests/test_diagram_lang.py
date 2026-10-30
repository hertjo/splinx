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
  p.tag = Text { string: "p"  fontSize: 12  center: p.dot.center + (0, -14) }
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
    assert st.blocks[1].where == [("Subset", ["x", "y"])]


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
    assert np.allclose(sh["p.tag"].num("center"), sh["p.dot"].num("center") + [0, -14]), "a computed position"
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
