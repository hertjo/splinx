# Examples for splinx.chem.reactions. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% reaction
from splinx import chem
from splinx import draw as sx

# names resolve to molecules (the bundled ones need no network); the arrow written decides the kind
da = chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ")
ester = chem.reaction("acetic acid + ethanol <=> ethyl acetate + water", above="H₂SO₄", below="reflux")
with sx.doc("chem-reactions-reaction", 600, 220):
    da.draw(20, 20, 400)
    ester.draw(20, 110, 560)

# %% Reaction
from splinx import chem
from splinx import draw as sx

rxn = chem.Reaction([chem.example("hydroxide"), chem.example("bromomethane")],
                    [chem.example("methanol"), chem.example("bromide")], above="H₂O", name="SN2")
ch = rxn.changes()  # the bonds the atom mapping says break and form
with sx.doc("chem-reactions-Reaction", 560, 200):
    # lint-ok: the lone-pair dots the chem library draws touch their atom's symbol box, as textbooks draw them
    rxn.place(20, 20, 520, lone_pairs=True)
    rxn.draw()
    m = rxn.reactant(1)  # bromomethane as placed: its atoms' page positions
    x, y = m.xy(1)
    sx.circle(x, y, 9, stroke="#1EAAF3", width=1.2)
    sx.text("the carbon that is attacked: rxn.reactant(1).xy(1)", x, y + 50, 9, anchor="center", color="#1EAAF3")
    sx.text(f"bonds formed: {len(ch['formed'])}   broken: {len(ch['broken'])}", 280, 185, 9.5,
            anchor="center", color="#6C6A8E")
