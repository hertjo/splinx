# Examples for splinx.chem.textbooks. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% textbook
from splinx import chem
from splinx import draw as sx

# bundled reactions with their curly arrows: "sn2", "diels-alder", "acid-base", "esterification"
with sx.doc("chem-textbooks-textbook", 600, 300):
    # lint-ok: the lone-pair dots the chem library draws touch their atom's symbol box, as textbooks draw them
    chem.textbook("sn2").draw(20, 20, 560)
    chem.textbook("diels-alder").draw(80, 160, 440)

# %% Mechanism
from splinx import chem
from splinx import draw as sx

ab = chem.textbook("acid-base")  # a Mechanism: its reaction, curly arrows and default look
with sx.doc("chem-textbooks-Mechanism", 600, 230):
    # lint-ok: the lone-pair dots the chem library draws touch their atom's symbol box, as textbooks draw them
    ab.place(20, 30, 560)
    ab.draw()
    sx.text(f"{ab.reaction.name}: {ab.text}  ·  {len(ab.arrows)} curly arrows", 300, 215, 10, anchor="center",
            color="#6C6A8E")
