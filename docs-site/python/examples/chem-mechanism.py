# Examples for splinx.chem.mechanism. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% curly
from splinx import chem
from splinx import draw as sx

# a proton transfer drawn by hand: hydroxide's lone pair takes acetic acid's proton, the O–H pair goes to oxygen
acid, oh = chem.example("acetic acid"), chem.example("hydroxide")
rxn = chem.reaction([acid, oh], [chem.example("acetate"), chem.example("water")])
a, h = rxn.reactant(0), rxn.reactant(1)
arrows = [chem.curly(h.lone_pair(0), a.atom(7)),                  # lone pair → the proton
          chem.curly(a.bond(0, 7), a.atom(0), color="#1EAAF3")]   # O–H bond → its oxygen
with sx.doc("chem-mechanism-curly", 600, 150):
    # lint-ok: the lone-pair dots the chem library draws touch their atom's symbol box, as textbooks draw them
    rxn.place(20, 30, 560, lone_pairs=[a.atom(0), h.atom(0)], hydrogens=[a.atom(7), h.atom(1)], plus=False)
    rxn.draw()
    for c in arrows:
        c()

# %% Curly
from splinx import chem
from splinx import draw as sx

sn2 = chem.textbook("sn2").place(20, 20, 560)
c = sn2.reaction.reactant(1)                  # bromomethane as placed
arrow = chem.Curly(c.bond(1, 0), c.atom(0))   # the C–Br bond's pair moves onto bromine
with sx.doc("chem-mechanism-Curly", 300, 150):
    # lint-ok: the lone-pair dots the chem library draws touch their atom's symbol box, as textbooks draw them
    sn2.reaction.draw(show=("reactants",))
    arrow.draw()
    P = arrow.points()                        # its Bézier control points (pt)
    sx.poly(P, stroke="#9C9AE8", width=0.6, dash=[3, 2])
    for x, y in P:
        sx.circle(x, y, 2, fill="#1EAAF3")
    sx.text("arrow.points(): its Bézier control points", 150, 140, 9, anchor="center", color="#6C6A8E")
