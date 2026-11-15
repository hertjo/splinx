# Examples for splinx.chem.motion. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% ReactionMorph
from splinx import chem
from splinx import draw as sx
from splinx.chem.motion import ReactionMorph

# atoms glide from the reactants to the products while bonds break and form (rxn.animate() makes the same)
rxn = chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ")
rxn.place(10, 20, 300)
sx.add(rxn.before)
sx.wait(0.3)
sx.play(ReactionMorph(rxn, arc=0.5), duration=2.2)  # arc: how far the product swings on its way
sx.wait(0.4)
sx.Anim("chem-motion-ReactionMorph", 320, 190, fps=20).mp4()
