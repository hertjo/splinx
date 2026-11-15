# Examples for splinx.diagram.lang. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.
# A diagram from three short programs: a Domain (kinds of things), a Substance (the things of one diagram) and a
# Style (how each is drawn and what must hold).

# %% penrose
from splinx import draw as sx

domain = """
type Node
predicate Edge(Node a, Node b)
"""
substance = """
Node a, b, c, d, e
Edge(a, b)
Edge(b, c)
Edge(c, a)
Edge(c, d)
Edge(d, e)
AutoLabel All
"""
style = """
canvas { width = 360  height = 240 }
forall Node n {
  n.icon = Circle { r: 16  fillColor: #EEF2FF  strokeColor: #3B5BDB  strokeWidth: 1.5 }
  n.text = Equation { string: n.label  fontSize: "16px"  color: #16143C  center: n.icon.center }
}
forall Node m; Node n {
  ensure disjoint(m.icon, n.icon, 40)
}
forall Node m; Node n where Edge(m, n) {
  e = Arrow { strokeColor: #16143C  strokeWidth: 1.3 }
  encourage centerArrow(e, m.icon, n.icon, 4)
  encourage near(m.icon, n.icon, 50)
}
"""
D = sx.penrose(domain, substance, style, seed=2)
with sx.doc("diagram-lang-penrose", 360, 240):
    D()

# %% bundled
from splinx import draw as sx
from splinx.diagram.lang import bundled

# A bundled domain brings its Domain and Style: only the Substance is written.
domain, style = bundled("sets")
substance = "Set A, B, C, D\nSubset(B, A)\nSubset(C, A)\nDisjoint(B, C)\nDisjoint(D, A)\nAutoLabel All\n"
D = sx.penrose("sets", substance, x=230, y=0, seed=3, theme="light")
with sx.doc("diagram-lang-bundled", 880, 440):
    sx.text('bundled("sets"): the Domain', 10, 60, 15, "#3B5BDB")
    lines = [l for l in domain.strip().splitlines() if not l.startswith("--")]
    for k, line in enumerate(lines):
        sx.text(line.replace("predicate ", ""), 10, 88 + 20 * k, 12, "#16143C", font="Menlo")
    sx.text("the Substance", 10, 200, 15, "#3B5BDB")
    for k, line in enumerate(substance.strip().splitlines()):
        sx.text(line, 10, 228 + 20 * k, 12, "#16143C", font="Menlo")
    D()

# %% parse_domain
from splinx import draw as sx
from splinx.diagram.lang import parse_domain

# A Domain read into types (with their supertypes), predicates and functions, drawn as a type tree.
dom = parse_domain("""
type Shape
type Circle <: Shape
type Square <: Shape
type Point
predicate Inside(Point p, Shape s)
function Center(Shape s) -> Point
""")
pos = {"Shape": (110, 40), "Circle": (50, 120), "Square": (170, 120), "Point": (290, 40)}
with sx.doc("diagram-lang-parse_domain", 360, 220):
    for t, sup in dom.types.items():
        if sup:
            sx.arrow((pos[t][0], pos[t][1] - 14), (pos[sup][0], pos[sup][1] + 14), col="#6C6A8E", w=1)
    for t, (x, y) in pos.items():
        sx.rect(x - 38, y - 13, 76, 26, radius=6, fill="#EEF2FF", stroke="#3B5BDB")
        sx.text(t, x, y, 11, "#16143C", anchor="center", valign="middle")
    y = 168
    for name, args in dom.predicates.items():
        sx.text(f"predicate {name}({', '.join(args)})", 20, y, 10, "#3B5BDB", font="Menlo")
        y += 18
    for name, (args, out) in dom.functions.items():
        sx.text(f"function {name}({', '.join(args)}) -> {out}", 20, y, 10, "#E8590C", font="Menlo")

# %% parse_substance
import numpy as np
from splinx import draw as sx
from splinx.diagram.lang import bundled, parse_domain, parse_substance

# A Substance read against the bundled sets Domain: its objects, labels and facts, drawn as a little fact graph.
dom = parse_domain(bundled("sets")[0])
sub = parse_substance("Set A, B, C, D\nSubset(B, A)\nSubset(D, B)\nDisjoint(C, A)\nIntersecting(D, C)\n"
                      "AutoLabel All\n", dom)
names = list(sub.objects)
pos = {n: np.array(p, float) for n, p in zip(names, [(180, 30), (90, 120), (270, 120), (180, 210)])}
colors = {"Subset": "#3B5BDB", "Disjoint": "#E8590C", "Intersecting": "#0CA678"}
with sx.doc("diagram-lang-parse_substance", 360, 250):
    for pred, (a, b) in sub.facts:
        u = (pos[b] - pos[a]) / np.linalg.norm(pos[b] - pos[a])
        sx.arrow(pos[a] + 18 * u, pos[b] - 18 * u, col=colors[pred], w=1.4)
        m = (pos[a] + pos[b]) / 2
        sx.text(pred, *m, 9, colors[pred], anchor="center", valign="middle", bg="#FFFFFF")
    for n in names:
        sx.circle(*pos[n], 15, fill="#F5F5FA", stroke="#16143C")
        sx.tex(sub.labels[n][0], *pos[n], 13, "#16143C", anchor="center", valign="middle")
        sx.text(sub.objects[n], pos[n][0], pos[n][1] + 26, 8, "#6C6A8E", anchor="center")

# %% parse_style
from splinx import draw as sx
from splinx.diagram.lang import bundled, parse_style

# A Style read into its canvas and blocks: what each block matches and the statements it runs.
st = parse_style(bundled("sets")[1])
with sx.doc("diagram-lang-parse_style", 640, 230):
    sx.text(f"canvas {st.canvas['width']:.0f} × {st.canvas['height']:.0f}, {len(st.blocks)} blocks", 10, 18, 12,
            "#16143C")
    for i, b in enumerate(st.blocks):
        x = 10 + 158 * i
        head = "; ".join(f"{t} {v}" for t, v in b.decls)
        cond = " ".join(f"{p}({', '.join(a)})" for p, a, *_ in b.where)
        sx.rect(x, 32, 148, 190, radius=8, fill="#F5F5FA", stroke="#DDE3F8")
        sx.text("forall " + head, x + 8, 50, 9.5, "#3B5BDB", font="Menlo")
        sx.text(("where " + cond) if cond else "", x + 8, 64, 9.5, "#E8590C", font="Menlo")
        for k, s in enumerate(b.body):
            what = s[1] if isinstance(s[1], str) else ".".join(s[1])
            sx.text(f"{s[0]} {what}", x + 8, 86 + 15 * k, 9.5, "#16143C", font="Menlo")

# %% PenroseError
from splinx import draw as sx
from splinx.diagram.lang import PenroseError, penrose

# A mistyped Substance ("Sett") is reported with its line; the corrected one draws.
try:
    penrose("sets", "Set A, B\nSett C\nSubset(B, A)\n", theme="light")
    message = "no error"
except PenroseError as e:
    message = str(e)
D = penrose("sets", "Set A, B, C\nSubset(B, A)\nDisjoint(C, A)\nAutoLabel All\n", x=330, y=0, theme="light", seed=1)
with sx.doc("diagram-lang-PenroseError", 970, 440):
    sx.rect(10, 120, 300, 200, radius=10, fill="#FFF0F0", stroke="#E03131", width=1.5)
    sx.text("PenroseError", 30, 158, 20, "#E03131", weight="bold")
    sx.text(message, 30, 196, 15, "#16143C", maxw=270)
    for k, line in enumerate(["Set A, B", "Sett C", "Subset(B, A)"]):
        sx.text(line, 30, 240 + 22 * k, 14, "#E03131" if k == 1 else "#6C6A8E", font="Menlo")
    D()
