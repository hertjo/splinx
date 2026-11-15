# Examples for splinx.chem.atommap. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% atom_map
from splinx import chem
from splinx import draw as sx
from splinx.chem.atommap import atom_map

# which reactant atom becomes which product atom: the same number marks the same atom on both sides
R = [chem.example("butadiene"), chem.example("ethylene")]
P = [chem.example("cyclohexene")]
m = atom_map(R, P)
rxn = chem.reaction(R, P)
with sx.doc("chem-atommap-atom_map", 560, 200):
    rxn.place(20, 20, 520, color=False, ink="#9C9AE8")
    rxn.draw()
    k = 0
    for (ri, ra), (pi, pa) in sorted(m.items()):
        if R[ri].elements[ra] == "H":
            continue
        k += 1
        for x, y in (rxn.reactant(ri).xy(ra), rxn.product(pi).xy(pa)):
            sx.circle(x, y, 8, fill="#1EAAF3")
            sx.text(str(k), x, y + 3.3, 9, anchor="center", color="#FFFFFF", bg="#1EAAF3")

# %% changes
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.chem.atommap import atom_map, changes

R = [chem.example("butadiene"), chem.example("ethylene")]
P = [chem.example("cyclohexene")]
ch = changes(R, P, atom_map(R, P))  # bonds broken, formed and changed in order
rxn = chem.reaction(R, P)
with sx.doc("chem-atommap-changes", 560, 160):
    rxn.place(20, 20, 520, color=False)
    rxn.draw()
    p = rxn.product(0)
    for (_, a), (_, b) in ch["formed"]:  # the two new σ bonds, on the product
        sx.line(*p.xy(a), *p.xy(b), stroke="#1EAAF3", width=5, opacity=60)
    r = [rxn.reactant(0), rxn.reactant(1)]
    for ((ma, a), (mb, b)), old, new in ch["order"]:  # bonds whose order changes, on the reactants
        sx.line(*r[ma].xy(a), *r[mb].xy(b), stroke="#6B67EE", width=5, opacity=45)
    sx.text(f"formed: {len(ch['formed'])}  (blue)    order changed: {len(ch['order'])}  (violet)    "
            f"broken: {len(ch['broken'])}", 280, 150, 9.5, anchor="center", color="#16143C")

# %% Graph
import numpy as np

from splinx import chem
from splinx import draw as sx
from splinx.chem.atommap import Graph

# the reactants of one side as one graph, atoms numbered through: names[i] = (molecule, atom)
G = Graph([chem.example("hydroxide"), chem.example("bromomethane")])
ang = np.linspace(0, 2 * np.pi, G.n, endpoint=False) + np.pi / 2
X, Y = 130 + 85 * np.cos(ang), 110 - 85 * np.sin(ang)
cols = ["#1EAAF3", "#6B67EE"]
with sx.doc("chem-atommap-Graph", 420, 220):
    for (a, b), order in G.bonds.items():
        sx.line(X[a], Y[a], X[b], Y[b], stroke="#16143C", width=1.2 * order)
    for i in range(G.n):
        sx.circle(X[i], Y[i], 12, fill=cols[G.names[i][0]])
        sx.text(G.el[i], X[i], Y[i] + 4, 11, anchor="center", color="#FFFFFF", bg=cols[G.names[i][0]])
    sx.text(f"G.n = {G.n} atoms, {len(G.bonds)} bonds", 250, 70, 10, color="#16143C")
    sx.text("blue: molecule 0 (hydroxide)", 250, 95, 9.5, color=cols[0])
    sx.text("violet: molecule 1 (bromomethane)", 250, 115, 9.5, color=cols[1])

# %% cost
from splinx import chem
from splinx import draw as sx
from splinx.chem.atommap import Graph, atom_map, cost

R = [chem.example("hydroxide"), chem.example("bromomethane")]
P = [chem.example("methanol"), chem.example("bromide")]
GR, GP = Graph(R), Graph(P)
best = {GR.index[k]: GP.index[v] for k, v in atom_map(R, P).items()}
# a naive pairing for comparison: each element's atoms in the order they are listed
naive, used = {}, set()
for r in range(GR.n):
    p = next(q for q in range(GP.n) if GP.el[q] == GR.el[r] and q not in used)
    naive[r] = p
    used.add(p)
rows = [("naive pairing by order", cost(GR, GP, naive)), ("atom_map", cost(GR, GP, best))]
with sx.doc("chem-atommap-cost", 420, 150):
    sx.text("bond changes implied (broken and formed count 2 each)", 20, 26, 10, color="#16143C")
    for k, (label, c) in enumerate(rows):
        y = 50 + 40 * k
        sx.text(label, 20, y + 15, 10, color="#16143C")
        sx.rect(170, y, 18 * c, 22, fill=["#C9C6FF", "#1EAAF3"][k])
        sx.text(f"{c:g}", 176 + 18 * c, y + 15, 10, color="#16143C")
