from splinx import draw as sx

# diagrams laid out by an optimiser from declared facts: a Domain names the kinds of object and relation, a
# Substance states the facts, and a Style says how each fact is drawn and what must hold on the page
SETS_DOMAIN = """type Set
predicate Subset(Set a, Set b)
predicate Disjoint(Set a, Set b)
predicate Intersecting(Set a, Set b)"""
SETS = """Set A, B, C, D, E
Subset(B, A)
Subset(C, A)
Disjoint(B, C)
Disjoint(D, A)
Intersecting(E, D)
Intersecting(E, A)
Disjoint(E, B)
Disjoint(E, C)
AutoLabel All"""
SETS_STYLE = """canvas { width = 330  height = 250 }
forall Set x {
  x.icon = Circle { r: ?  fillColor: rgba(0.23, 0.36, 0.86, 0.12)  strokeColor: #3B5BDB  strokeWidth: 1.2 }
  x.text = Equation { string: x.label  fontSize: "13px"  color: #1A1F4A }
  ensure contains(x.icon, x.text, 3)
  ensure minSize(x.icon, 18)
  ensure maxSize(x.icon, 72)
  encourage near(x.text, x.icon, 10)
  layer x.text above x.icon
}
forall Set x; Set y where Subset(x, y) {
  ensure contains(y.icon, x.icon, 6)
  ensure smallerThan(x.icon, y.icon, 0.7)
  ensure disjoint(y.text, x.icon, 4)
  layer x.icon above y.icon
}
forall Set x; Set y where Disjoint(x, y) { ensure disjoint(x.icon, y.icon, 10) }
forall Set x; Set y where Intersecting(x, y) {
  ensure overlapping(x.icon, y.icon, 22)
  ensure disjoint(x.text, y.icon, 3)
  ensure disjoint(y.text, x.icon, 3)
}"""

GRAPH_DOMAIN = """type Node
predicate Edge(Node a, Node b)
predicate Root(Node a)"""
GRAPH = """Node a, b, c, d, e, f, g
Edge(a, b)
Edge(a, c)
Edge(b, d)
Edge(c, d)
Edge(d, e)
Edge(e, f)
Edge(c, f)
Edge(f, g)
Root(a)
AutoLabel All"""
GRAPH_STYLE = """canvas { width = 330  height = 250 }
forall Node x {
  x.icon = Circle { r: 13  fillColor: #DBE4FF  strokeColor: #3B5BDB  strokeWidth: 1.2 }
  x.text = Equation { string: x.label  fontSize: "13px"  center: x.icon.center  color: #1A1F4A }
}
forall Node x; Node y {
  ensure disjoint(x.icon, y.icon, 22)
  encourage repel(x.icon, y.icon, 0.02)
}
forall Node a; Node b where Edge(a, b) as e {
  e.arrow = Arrow { start: (?, ?)  end: (?, ?)  strokeColor: #495057  strokeWidth: 1.2 }
  encourage centerArrow(e.arrow, a.icon, b.icon, 4)
  encourage near(a.icon, b.icon, 52)
}
forall Node r where Root(r) {
  override r.icon.fillColor = #FFE8CC
  override r.icon.strokeColor = #E8590C
}"""

with sx.doc("science-figures-diagrams-penrose", 700, 290):
    for k, (dom, sub, sty, seed, title) in enumerate([
            (SETS_DOMAIN, SETS, SETS_STYLE, 3, "Subset, Disjoint and Intersecting sets"),
            (GRAPH_DOMAIN, GRAPH, GRAPH_STYLE, 1, "A directed graph from its root")]):
        D = sx.penrose(dom, sub + "\n", sty, x=20 + 350 * k, y=6, seed=seed)    # solved: every fact holds
        D()
        sx.tex(title, 185 + 350 * k, 280, 11, anchor="center")
