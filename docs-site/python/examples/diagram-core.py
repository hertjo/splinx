# Examples for splinx.diagram.core. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Penrose
from splinx import draw as sx

# Three sets: B inside A, C apart from A. Sizes and places are free ("?" by default); the optimiser finds them.
D = sx.Penrose(360, 240, seed=4)
A = D.circle(fill="#9FD3F5", opacity=60, stroke="#3B5BDB", stroke_width=1.5)
B = D.circle(fill="#3B5BDB", opacity=45, stroke="#3B5BDB", stroke_width=1.5)
C = D.circle(fill="#96E0C2", opacity=60, stroke="#0CA678", stroke_width=1.5)
D.ensure("contains", A, B, 10)
D.ensure("disjoint", A, C, 16)
D.ensure("minSize", B, 22)
D.ensure("minSize", C, 30)
D.ensure("smallerThan", B, A, 0.55)
la, lb, lc = (D.equation(f"${n}$", size=18, color="#16143C") for n in "ABC")
D.ensure("contains", A, la, 3)
D.ensure("disjoint", la, B, 4)                           # A's label inside A but outside B
D.ensure("contains", B, lb, 3)
D.ensure("contains", C, lc, 3)
D.encourage("sameCenter", lb, B, weight=0.02)
D.encourage("sameCenter", lc, C, weight=0.02)
D.solve()
with sx.doc("diagram-core-Penrose", 360, 240):
    sx.rect(0, 0, 360, 240, radius=10, stroke="#DDE3F8", width=1)
    D()

# %% Solution
from splinx import draw as sx

# One diagram, three seeds: three valid layouts. Each Solution keeps its parameters x, its largest violation and
# the optimiser's path; D.draw(s.x) draws it (here moved side by side).
D = sx.Penrose(200, 160, seed=0)
A = D.circle(fill="#DDEFFA", stroke="#3B5BDB", stroke_width=1.4)
B = D.circle(fill="#3B5BDB", opacity=55)
C = D.rect(fill="#FFE8D6", stroke="#E8590C", stroke_width=1.2)
D.ensure("contains", A, B, 6)
D.ensure("disjoint", A, C, 10)
D.ensure("minSize", C, 18)
D.ensure("minSize", B, 14)
sols = D.variations(3, seed=2)
with sx.doc("diagram-core-Solution", 650, 210):
    for i, s in enumerate(sols):
        ox = 10 + 215 * i
        sx.rect(ox, 0, 200, 160, radius=8, stroke="#DDE3F8", width=1)
        sx.shift(lambda s=s: D.draw(s.x), ox, 0)()
        sx.text(f"seed {s.seed}: violation {s.violation:.2f} pt", ox + 100, 184, 12,
                "#16143C", anchor="center")
        sx.text("ok" if s.ok else "not satisfied", ox + 100, 202, 12, "#0CA678" if s.ok else "#E8590C", anchor="center")
